//! The offer protocol, beside iroh-blobs': one request and one reply on a stream of their own, each a JSON message
//! after its length. A sender offers a file and waits for the answer; a receiver says when it has the whole file, so
//! the sender can drop its copy; either side cancels.

use std::io;
use std::sync::Arc;

use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::protocol::{AcceptError, ProtocolHandler};
use iroh_blobs::Hash;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::node::Shared;
use crate::transfer::FileInfo;

/// The protocol's name, which an endpoint accepts beside iroh-blobs'.
pub(crate) const ALPN: &[u8] = b"nitro-ui-iroh-send/offer/1";

/// The largest message either side takes, so a broken peer can't make it allocate without bound. An offer is a few
/// hundred bytes.
const MAX_MESSAGE_LENGTH: usize = 16 * 1024;

/// The longest file name, in bytes, as most file systems allow.
const MAX_NAME_LENGTH: usize = 255;
/// The longest phone name, in bytes.
const MAX_SENDER_LENGTH: usize = 128;
/// The longest MIME type, in bytes, as RFC 6838 allows.
const MAX_MIME_TYPE_LENGTH: usize = 255;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum Request {
    /// A file the sender would like to send, by its hash.
    Offer {
        hash: Hash,
        #[serde(flatten)]
        file: FileInfo,
    },
    /// The receiver has the whole file, so the sender can drop it.
    Done { hash: Hash },
    /// The other side gave up on the transfer of this file.
    Cancel { hash: Hash },
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum Reply {
    Accept,
    Decline,
    Acknowledge,
}

/// Takes the offer protocol's connections for a node.
#[derive(Clone)]
pub(crate) struct OfferProtocol(pub(crate) Arc<Shared>);

impl std::fmt::Debug for OfferProtocol {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("OfferProtocol")
    }
}

impl ProtocolHandler for OfferProtocol {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let peer = connection.remote_id();
        // Each request comes on a stream of its own, and an offer's waits for the user, so each is handled apart.
        while let Ok((send, receive)) = connection.accept_bi().await {
            let shared = Arc::clone(&self.0);
            tokio::spawn(async move {
                let _ = answer(&shared, peer, send, receive).await;
            });
        }
        Ok(())
    }
}

async fn answer(
    shared: &Arc<Shared>,
    peer: iroh::EndpointId,
    mut send: SendStream,
    mut receive: RecvStream,
) -> io::Result<()> {
    let request: Request = read(&mut receive).await?;
    let reply = match request {
        Request::Offer { hash, file } => {
            if !is_valid(&file) {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "an offer out of bounds"));
            }
            let decision = shared.offered(peer, hash, file);
            // The sender closing the stream withdraws the offer, as cancelling it before it's answered does.
            let is_accepted = tokio::select! {
                decision = decision => decision.unwrap_or(false),
                _ = send.stopped() => {
                    shared.withdrawn(peer, hash);
                    return Ok(());
                }
            };
            if is_accepted { Reply::Accept } else { Reply::Decline }
        }
        Request::Done { hash } => {
            shared.delivered(peer, hash);
            Reply::Acknowledge
        }
        Request::Cancel { hash } => {
            shared.withdrawn(peer, hash);
            Reply::Acknowledge
        }
    };
    write(&mut send, &reply).await?;
    send.finish().map_err(io::Error::other)?;
    // Waits for the reply to reach the other side before the connection can close.
    let _ = send.stopped().await;
    Ok(())
}

/// Sends a request on a new stream of `connection`, and waits for its reply, however long the other side takes.
pub(crate) async fn request(connection: &Connection, request: &Request) -> io::Result<Reply> {
    let (mut send, mut receive) = connection.open_bi().await.map_err(io::Error::other)?;
    write(&mut send, request).await?;
    send.finish().map_err(io::Error::other)?;
    read(&mut receive).await
}

fn is_valid(file: &FileInfo) -> bool {
    (1..=MAX_NAME_LENGTH).contains(&file.name.len())
        && file.sender.len() <= MAX_SENDER_LENGTH
        && file.mime_type.len() <= MAX_MIME_TYPE_LENGTH
}

async fn write(stream: &mut SendStream, message: &impl Serialize) -> io::Result<()> {
    let json = serde_json::to_vec(message)?;
    if json.len() > MAX_MESSAGE_LENGTH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a message over the size limit",
        ));
    }
    let length = u32::try_from(json.len()).map_err(io::Error::other)?;
    let mut bytes = Vec::with_capacity(4 + json.len());
    bytes.extend_from_slice(&length.to_be_bytes());
    bytes.extend_from_slice(&json);
    stream.write_all(&bytes).await.map_err(io::Error::other)
}

async fn read<T: DeserializeOwned>(stream: &mut RecvStream) -> io::Result<T> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).await.map_err(io::Error::other)?;
    let length = usize::try_from(u32::from_be_bytes(length)).unwrap_or(usize::MAX);
    if length > MAX_MESSAGE_LENGTH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "a message over the size limit",
        ));
    }
    let mut json = vec![0; length];
    stream.read_exact(&mut json).await.map_err(io::Error::other)?;
    serde_json::from_slice(&json).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
