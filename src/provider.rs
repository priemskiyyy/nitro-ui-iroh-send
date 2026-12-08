//! What iroh-blobs tells the sender as it serves: a phone connecting, asking for a file, and how far it's got. Only
//! a phone something is being sent to may connect, and it may fetch only what it was offered.

use std::collections::HashMap;
use std::sync::Arc;

use iroh::EndpointId;
use iroh_blobs::provider::events::{AbortReason, ProviderMessage, RequestUpdate};
use tokio::sync::mpsc;

use crate::node::Shared;
use crate::transfer::Direction;

pub(crate) async fn watch(shared: Arc<Shared>, mut messages: mpsc::Receiver<ProviderMessage>) {
    let mut connections: HashMap<u64, EndpointId> = HashMap::new();
    while let Some(message) = messages.recv().await {
        match message {
            ProviderMessage::ClientConnected(message) => {
                let peer = message.inner.endpoint_id.filter(|peer| shared.is_sending_to(*peer));
                if let Some(peer) = peer {
                    connections.insert(message.inner.connection_id, peer);
                }
                let _ = message.tx.send(peer.map(|_| ()).ok_or(AbortReason::Permission)).await;
            }
            ProviderMessage::ConnectionClosed(message) => {
                connections.remove(&message.inner.connection_id);
            }
            ProviderMessage::GetRequestReceived(message) => {
                // The receiver asks for what it lacks, so it has the file up to where its first range starts. With
                // nothing asked for, it has the whole file.
                // The closure stands in for ChunkNum::to_bytes, which can't be named: ChunkNum is bao-tree's, and
                // iroh-blobs doesn't re-export it.
                #[allow(clippy::redundant_closure_for_method_calls)]
                let from = message
                    .inner
                    .request
                    .ranges
                    .iter()
                    .next()
                    .and_then(|ranges| ranges.boundaries().first())
                    .map_or(u64::MAX, |chunk| chunk.to_bytes());
                let id = connections
                    .get(&message.inner.connection_id)
                    .and_then(|peer| shared.find(*peer, message.inner.request.hash, Direction::Outgoing));
                let _ = message
                    .tx
                    .send(id.as_ref().map(|_| ()).ok_or(AbortReason::Permission))
                    .await;
                if let Some(id) = id {
                    tokio::spawn(follow(Arc::clone(&shared), id, from, message.rx));
                }
            }
            // The event mask asks for none of these: fetching several files at once, pushing, observing and
            // throttling are disabled, and connections and fetches are intercepted, not notified.
            ProviderMessage::ClientConnectedNotify(_)
            | ProviderMessage::GetRequestReceivedNotify(_)
            | ProviderMessage::GetManyRequestReceived(_)
            | ProviderMessage::GetManyRequestReceivedNotify(_)
            | ProviderMessage::PushRequestReceived(_)
            | ProviderMessage::PushRequestReceivedNotify(_)
            | ProviderMessage::ObserveRequestReceived(_)
            | ProviderMessage::ObserveRequestReceivedNotify(_)
            | ProviderMessage::Throttle(_) => {}
        }
    }
}

/// Follows one fetch of a file being sent, which starts at `from`: its progress, and whether it was cut.
async fn follow(shared: Arc<Shared>, id: String, from: u64, mut updates: irpc::channel::mpsc::Receiver<RequestUpdate>) {
    let mut is_started = false;
    let mut is_completed = false;
    while let Ok(Some(update)) = updates.recv().await {
        match update {
            RequestUpdate::Started(_) => {
                is_started = true;
                shared.fetch_started(&id, from);
            }
            RequestUpdate::Progress(progress) => shared.progress(&id, progress.end_offset),
            // A completed fetch ends with the receiver saying it has the whole file, which ends the transfer.
            RequestUpdate::Completed(_) => is_completed = true,
            RequestUpdate::Aborted(_) => {}
        }
    }
    if is_started {
        shared.fetch_ended(&id, is_completed);
    }
}
