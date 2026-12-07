//! Receiving: fetching what the store lacks of a file, again and again until it's whole, then moving it out of the
//! store and telling the sender.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use iroh::endpoint::{Connection, ConnectionError};
use iroh::{EndpointAddr, EndpointId};
use iroh_blobs::api::blobs::{BlobStatus, ExportMode, ExportOptions};
use iroh_blobs::api::remote::GetProgressItem;
use iroh_blobs::get::GetError;
use iroh_blobs::get::fsm::DecodeError;
use iroh_blobs::protocol::{ERR_INTERNAL, ERR_PERMISSION};
use iroh_blobs::{Hash, HashAndFormat};
use n0_future::StreamExt;
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use crate::node::{Shared, tag_name};
use crate::offer::{self, Request};
use crate::send::{DIAL_TIMEOUT, dial};
use crate::transfer::{Direction, FileInfo, State};

/// The pause between dials while the sender is out of reach, unless discovery finds it somewhere new first.
const REDIAL_DELAY: Duration = Duration::from_secs(1);
/// How many times the receiver tries to tell the sender it has the whole file.
const DONE_ATTEMPTS: u32 = 3;

/// How a fetch ended.
enum Fetched {
    Whole,
    /// The link dropped, or never came up: what arrived stays, and the next fetch asks for the rest.
    Cut,
    /// The sender no longer sends the file to this phone: it was cancelled or given up there while the link was down.
    Withdrawn,
    /// The sender sent data that didn't match the hash, more than it offered, or nothing at all for it.
    Refused,
    /// What arrived couldn't be written: the disk is full, most likely.
    Unwritable,
}

pub(crate) async fn receive(shared: Arc<Shared>, id: String, peer: EndpointId, hash: Hash, file: FileInfo) {
    let tag = tag_name(Direction::Incoming, &id);
    // Tagged before the first byte, so that garbage collection keeps a partial file for the next fetch to finish.
    if shared.store.tags().set(&tag, HashAndFormat::raw(hash)).await.is_err() {
        shared.end(&id, State::Failed);
        return;
    }
    let mut address = shared.peer_address(peer);
    loop {
        match fetch(&shared, &id, &mut address, hash, file.size).await {
            Fetched::Whole => break,
            // The sender would otherwise wait for this phone to come back for the rest, however long it took.
            Fetched::Refused | Fetched::Unwritable => {
                if shared.end(&id, State::Failed) {
                    shared.tell_cancelled(peer, hash);
                }
                return;
            }
            Fetched::Withdrawn => {
                shared.end(&id, State::Cancelled);
                return;
            }
            Fetched::Cut => shared.pause(&id),
        }
        tokio::select! {
            _ = address.changed() => {}
            () = sleep(REDIAL_DELAY) => {}
        }
    }
    let Some(path) = export(&shared, &id, hash, &file).await else {
        shared.end(&id, State::Failed);
        return;
    };
    let _ = shared.store.tags().delete(&tag).await;
    shared.received(&id, path);
    // The sender holds the file until it hears this, or until it's cancelled there.
    if let Some(connection) = dial(&shared, &mut address, offer::ALPN, DONE_ATTEMPTS).await {
        let _ = offer::request(&connection, &Request::Done { hash }).await;
    }
}

/// Fetches what the store lacks of the file, over one connection.
async fn fetch(
    shared: &Shared,
    id: &str,
    address: &mut watch::Receiver<EndpointAddr>,
    hash: Hash,
    size: u64,
) -> Fetched {
    let content = HashAndFormat::raw(hash);
    let Ok(local) = shared.store.remote().local(content).await else {
        return Fetched::Cut;
    };
    if local.is_complete() {
        return Fetched::Whole;
    }
    let base = local.local_bytes();
    shared.update(id, |transfer| transfer.rebase(base));
    let target = address.borrow_and_update().clone();
    let Ok(Ok(connection)) = timeout(DIAL_TIMEOUT, shared.endpoint.connect(target, iroh_blobs::ALPN)).await else {
        return Fetched::Cut;
    };
    shared.resume(id, base);
    let mut items = shared.store.remote().fetch(connection.clone(), content).stream();
    while let Some(item) = items.next().await {
        match item {
            GetProgressItem::Progress(fetched) => {
                let bytes = base.saturating_add(fetched);
                // A sender that lied about the size is stopped once it sends more than it offered.
                if bytes > size {
                    return Fetched::Refused;
                }
                shared.progress(id, bytes);
            }
            GetProgressItem::Done(_) => return Fetched::Whole,
            GetProgressItem::Error(error) => return failure_of(&error, &connection),
        }
    }
    Fetched::Cut
}

/// How a fetch that went wrong ended. A sender with nothing valid to send, or a disk that takes no more, ends the
/// transfer; anything else is the link, and worth dialing again.
fn failure_of(error: &GetError, connection: &Connection) -> Fetched {
    // Dialing again would only fill the disk up to the same byte.
    if matches!(error, GetError::LocalFailure { .. }) {
        return Fetched::Unwritable;
    }
    // A sender that isn't sending this phone the file closes the connection as it comes in, which the error carries
    // only when it came from reading or writing a stream, and the connection always.
    let code = error.iroh_error_code().or_else(|| match connection.close_reason() {
        Some(ConnectionError::ApplicationClosed(close)) => Some(close.error_code),
        _ => None,
    });
    if code == Some(ERR_PERMISSION) {
        return Fetched::Withdrawn;
    }
    // The sender checks what it reads from disk against the hash too, and resets the stream when it doesn't match.
    if code == Some(ERR_INTERNAL) || is_corrupt(error) {
        return Fetched::Refused;
    }
    Fetched::Cut
}

/// Whether the sender sent data that doesn't match the hash, or none for it.
fn is_corrupt(error: &GetError) -> bool {
    let GetError::Decode { source, .. } = error else {
        return false;
    };
    matches!(
        source,
        DecodeError::ChunkNotFound { .. }
            | DecodeError::ParentNotFound { .. }
            | DecodeError::LeafNotFound { .. }
            | DecodeError::ParentHashMismatch { .. }
            | DecodeError::LeafHashMismatch { .. }
    )
}

/// Moves the whole file out of the store, under the name the sender gave it, after checking it's the size offered.
async fn export(shared: &Shared, id: &str, hash: Hash, file: &FileInfo) -> Option<PathBuf> {
    let Ok(BlobStatus::Complete { size }) = shared.store.blobs().status(hash).await else {
        return None;
    };
    if size != file.size {
        return None;
    }
    let folder = shared.received_folder(id);
    tokio::fs::create_dir_all(&folder).await.ok()?;
    let path = folder.join(safe_name(&file.name));
    shared
        .store
        .blobs()
        .export_with_opts(ExportOptions {
            hash,
            // Moved, not copied: the store lets go of the file and only references it until garbage collection.
            mode: ExportMode::TryReference,
            target: path.clone(),
        })
        .finish()
        .await
        .ok()?;
    Some(path)
}

/// The sender's file name, made safe to save under: its last component, without control characters.
fn safe_name(name: &str) -> String {
    let last = Path::new(name)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let safe: String = last.chars().filter(|character| !character.is_control()).collect();
    if safe.is_empty() || safe.starts_with('.') {
        return format!("file{safe}");
    }
    safe
}
