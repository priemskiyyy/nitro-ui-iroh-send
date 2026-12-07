//! Sending: hashing the file where it is, then offering it and waiting for the answer. What the receiver fetches
//! afterwards, iroh-blobs serves, and `provider` follows.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iroh::endpoint::Connection;
use iroh::{EndpointAddr, EndpointId};
use iroh_blobs::BlobFormat;
use iroh_blobs::api::blobs::{AddPathOptions, AddProgressItem, ImportMode};
use n0_future::StreamExt;
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use crate::node::{Shared, tag_name};
use crate::offer::{self, Reply, Request};
use crate::transfer::{Direction, State};

/// How long a dial may take before it's given up. A handshake on a local network takes milliseconds.
pub(crate) const DIAL_TIMEOUT: Duration = Duration::from_secs(3);
/// How many times an offer is dialed before the sender gives up, a second apart.
const OFFER_ATTEMPTS: u32 = 5;

pub(crate) async fn send(shared: Arc<Shared>, id: String, peer: EndpointId, path: PathBuf) {
    let Some(hash) = prepare(&shared, &id, path).await else {
        shared.end(&id, State::Failed);
        return;
    };
    let Some(file) = shared.update(&id, |transfer| {
        transfer.hash = Some(hash);
        transfer.state = State::Offered;
        transfer.bytes = 0;
        transfer.file.clone()
    }) else {
        return;
    };
    shared.changed();
    let mut address = shared.peer_address(peer);
    let Some(connection) = dial(&shared, &mut address, offer::ALPN, OFFER_ATTEMPTS).await else {
        shared.end(&id, State::Failed);
        return;
    };
    // However long the other phone's user takes to answer: cancelling this transfer stops this task, which closes the
    // stream and withdraws the offer.
    match offer::request(&connection, &Request::Offer { hash, file }).await {
        Ok(Reply::Accept) => shared.accepted(&id),
        Ok(Reply::Decline) => {
            shared.end(&id, State::Declined);
        }
        Ok(Reply::Acknowledge) | Err(_) => {
            shared.end(&id, State::Failed);
        }
    }
}

/// Hashes the file where it is, without copying it into the store, and keeps it there under the transfer's tag.
async fn prepare(shared: &Shared, id: &str, path: PathBuf) -> Option<iroh_blobs::Hash> {
    let mut items = shared
        .store
        .blobs()
        .add_path_with_opts(AddPathOptions {
            path,
            format: BlobFormat::Raw,
            mode: ImportMode::TryReference,
        })
        .stream()
        .await;
    while let Some(item) = items.next().await {
        match item {
            AddProgressItem::Size(size) => {
                shared.update(id, |transfer| transfer.file.size = size);
            }
            AddProgressItem::CopyProgress(bytes) | AddProgressItem::OutboardProgress(bytes) => {
                shared.progress(id, bytes);
            }
            AddProgressItem::CopyDone => {}
            AddProgressItem::Done(temporary) => {
                let hash = temporary.hash();
                shared
                    .store
                    .tags()
                    .set(tag_name(Direction::Outgoing, id), temporary.hash_and_format())
                    .await
                    .ok()?;
                return Some(hash);
            }
            AddProgressItem::Error(_) => return None,
        }
    }
    None
}

/// Dials `address`, a second apart, up to `attempts` times, taking the latest address each time.
pub(crate) async fn dial(
    shared: &Shared,
    address: &mut watch::Receiver<EndpointAddr>,
    alpn: &[u8],
    attempts: u32,
) -> Option<Connection> {
    for attempt in 1..=attempts {
        let target = address.borrow_and_update().clone();
        if let Ok(Ok(connection)) = timeout(DIAL_TIMEOUT, shared.endpoint.connect(target, alpn)).await {
            return Some(connection);
        }
        if attempt < attempts {
            sleep(Duration::from_secs(1)).await;
        }
    }
    None
}
