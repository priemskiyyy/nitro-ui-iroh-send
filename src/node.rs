//! A node: the iroh endpoint, the iroh-blobs store on disk, and the transfers under way.

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iroh::endpoint::{IdleTimeout, QuicTransportConfig, presets};
use iroh::protocol::Router;
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey, Watcher};
use iroh_blobs::provider::events::{ConnectMode, EventMask, EventSender, ObserveMode, RequestMode, ThrottleMode};
use iroh_blobs::store::GcConfig;
use iroh_blobs::store::fs::FsStore;
use iroh_blobs::store::fs::options::Options;
use iroh_blobs::{BlobsProtocol, Hash, HashAndFormat};
use n0_future::StreamExt;
use tokio::runtime::{Handle, Runtime};
use tokio::sync::{oneshot, watch};

use crate::offer::{self, OfferProtocol, Request};
use crate::records::{self, Record};
use crate::transfer::{Direction, FileInfo, State, Transfer};
use crate::{provider, receive, send};

/// How often a link that has nothing to send pings, and how long one that hears nothing lives. Short, so that a
/// phone walked out of range shows as paused within seconds, and the receiver starts dialing it again.
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(1);
const IDLE_TIMEOUT: Duration = Duration::from_secs(5);

/// How often blobs no transfer holds any more are deleted.
const GC_INTERVAL: Duration = Duration::from_secs(10);

/// The least time between two progress notices, so the UI hears a few times a second, not for every 16 KiB.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// How often the UI hears of transfers under way when no bytes move, so a link that went quiet shows no speed within
/// a second or two of the speed's window, not only once the idle timeout gives up on it.
const QUIET_NOTICE_INTERVAL: Duration = Duration::from_secs(1);

/// How long closing waits for the runtime's tasks to stop.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

/// How long after its acceptance a transfer that hasn't ended is given up, when the app opens next: the other phone is
/// gone for good, or its user forgot, and half a video shouldn't hold the disk forever.
const ABANDON_AFTER: Duration = Duration::from_hours(24);

/// How many times a phone tries to tell the other that it cancelled. If none gets through, a receiver learns when it
/// next asks for the file and the sender refuses.
const CANCEL_ATTEMPTS: u32 = 3;

/// The most a TXT record's value may hold, less `addrs=`.
const MAX_ADVERTISED_LENGTH: usize = 249;

/// What a listener hears about.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrohSendEvent {
    /// A transfer was offered, moved or ended. Told once, the listener isn't told again until the transfers are
    /// pulled, and progress at most four times a second.
    Transfers = 0,
    /// The endpoint's addresses changed, so what's advertised should change too.
    Addresses = 1,
}

/// Called from the node's own threads, never from the one that created it.
pub type IrohSendListener = unsafe extern "C" fn(context: *mut c_void, event: IrohSendEvent);

/// A C callback and the context it's called with.
pub(crate) struct Listener {
    callback: IrohSendListener,
    context: *mut c_void,
}

// SAFETY: whoever creates a node promises that its listener may be called with its context from any thread, until the
// node is destroyed.
unsafe impl Send for Listener {}
// SAFETY: as above, from several threads at once too.
unsafe impl Sync for Listener {}

impl Listener {
    /// # Safety
    ///
    /// `callback` must be safe to call with `context` from any thread, at once from several, until the node that
    /// holds this listener is closed.
    pub(crate) unsafe fn new(callback: IrohSendListener, context: *mut c_void) -> Self {
        Self { callback, context }
    }

    fn tell(&self, event: IrohSendEvent) {
        // SAFETY: `new`'s caller promised the callback may be called with the context from any thread.
        unsafe { (self.callback)(self.context, event) };
    }
}

/// What the node's tasks share.
pub(crate) struct Shared {
    pub(crate) endpoint: Endpoint,
    pub(crate) store: FsStore,
    runtime: Handle,
    folder: PathBuf,
    /// The newest first.
    transfers: Mutex<Vec<Transfer>>,
    /// Where each phone the node has heard of can be dialed, which the tasks dialing it watch.
    peers: Mutex<HashMap<EndpointId, watch::Sender<EndpointAddr>>>,
    listener: Listener,
    /// Whether the listener was told of a change that hasn't been pulled yet.
    is_pull_due: AtomicBool,
    /// Whether the node is closing, which shuts the store down under the transfers' tasks: what fails then is no fault
    /// of the transfers, which pick up when a node opens the folder again.
    is_closing: AtomicBool,
    last_progress_notice: Mutex<Instant>,
    last_id: Mutex<u64>,
}

impl Shared {
    fn records_path(&self) -> PathBuf {
        self.folder.join("transfers.json")
    }

    /// A transfer id that no other transfer on this phone has: the time in nanoseconds, or one more than the last.
    pub(crate) fn next_id(&self) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX));
        let mut last = lock(&self.last_id);
        *last = now.max(*last + 1);
        format!("{:x}", *last)
    }

    /// Tells the listener the transfers changed, unless it hasn't pulled the last change yet.
    pub(crate) fn changed(&self) {
        if !self.is_pull_due.swap(true, Ordering::SeqCst) {
            self.listener.tell(IrohSendEvent::Transfers);
        }
    }

    /// Tells the listener of progress, at most four times a second.
    fn progressed(&self) {
        let mut last = lock(&self.last_progress_notice);
        if last.elapsed() < PROGRESS_INTERVAL {
            return;
        }
        *last = Instant::now();
        drop(last);
        self.changed();
    }

    pub(crate) fn update<R>(&self, id: &str, change: impl FnOnce(&mut Transfer) -> R) -> Option<R> {
        lock(&self.transfers)
            .iter_mut()
            .find(|transfer| transfer.id == id)
            .map(change)
    }

    pub(crate) fn add(&self, transfer: Transfer) {
        lock(&self.transfers).insert(0, transfer);
        self.changed();
    }

    /// The transfer under way of `hash` with `peer`, in `direction`.
    pub(crate) fn find(&self, peer: EndpointId, hash: Hash, direction: Direction) -> Option<String> {
        lock(&self.transfers)
            .iter()
            .find(|transfer| {
                transfer.peer == peer
                    && transfer.hash == Some(hash)
                    && transfer.direction == direction
                    && !transfer.state.is_finished()
            })
            .map(|transfer| transfer.id.clone())
    }

    /// Whether the node is sending anything to `peer`, which is all a phone may connect to fetch.
    pub(crate) fn is_sending_to(&self, peer: EndpointId) -> bool {
        lock(&self.transfers).iter().any(|transfer| {
            transfer.peer == peer && transfer.direction == Direction::Outgoing && !transfer.state.is_finished()
        })
    }

    /// Records bytes done, and tells the listener a few times a second.
    pub(crate) fn progress(&self, id: &str, bytes: u64) {
        self.update(id, |transfer| transfer.progress(bytes));
        self.progressed();
    }

    /// Marks a transfer the receiver is fetching again as moving, from `bytes`, what it found on its disk.
    pub(crate) fn resume(&self, id: &str, bytes: u64) {
        let is_changed = self.update(id, |transfer| {
            if transfer.state != State::Paused {
                return false;
            }
            transfer.rebase(bytes);
            transfer.resume();
            true
        });
        if is_changed == Some(true) {
            self.changed();
        }
    }

    /// The receiver started fetching what it lacks of a file being sent, which starts at `from`: what it had already
    /// didn't move now, even if this app was closed and forgot how far it got. If another fetch is still being served,
    /// its link died unnoticed: the receiver was killed, or lost the link, and came back before the idle timeout.
    pub(crate) fn fetch_started(&self, id: &str, from: u64) {
        let is_changed = self.update(id, |transfer| {
            transfer.fetches += 1;
            if transfer.state == State::Paused {
                transfer.rebase(from.min(transfer.file.size));
                transfer.resume();
                return true;
            }
            if transfer.state == State::Transferring && transfer.fetches > 1 {
                transfer.pause();
                transfer.rebase(from.min(transfer.file.size));
                transfer.resume();
                return true;
            }
            false
        });
        if is_changed == Some(true) {
            self.changed();
        }
    }

    /// A fetch of a file being sent ended. One that didn't get the whole file pauses the transfer, unless a newer one
    /// is being served.
    pub(crate) fn fetch_ended(&self, id: &str, is_completed: bool) {
        let is_changed = self.update(id, |transfer| {
            transfer.fetches = transfer.fetches.saturating_sub(1);
            if is_completed || transfer.fetches > 0 || transfer.state != State::Transferring {
                return false;
            }
            transfer.pause();
            true
        });
        if is_changed == Some(true) {
            self.changed();
        }
    }

    /// Marks a transfer as waiting for its link to come back.
    pub(crate) fn pause(&self, id: &str) {
        let is_changed = self.update(id, |transfer| {
            if transfer.state != State::Transferring {
                return false;
            }
            transfer.pause();
            true
        });
        if is_changed == Some(true) {
            self.changed();
        }
    }

    /// Marks a transfer accepted: the file starts moving, and the transfer is written down so it outlives the app.
    pub(crate) fn accepted(&self, id: &str) {
        self.update(id, Transfer::start);
        self.save_records();
        self.changed();
    }

    /// Ends a transfer, stops its task, and lets go of what it holds: the blob, which the next garbage collection
    /// deletes, and the sender's copy of the file. Returns false if it was over already, or the node is closing.
    pub(crate) fn end(&self, id: &str, state: State) -> bool {
        if self.is_closing.load(Ordering::SeqCst) {
            return false;
        }
        let Some((direction, path)) = self
            .update(id, |transfer| {
                if transfer.state.is_finished() {
                    return None;
                }
                if let Some(answer) = transfer.answer.take() {
                    let _ = answer.send(false);
                }
                transfer.finish(state);
                let path = (transfer.direction == Direction::Outgoing)
                    .then(|| transfer.path.take())
                    .flatten();
                Some((transfer.direction, path))
            })
            .flatten()
        else {
            return false;
        };
        self.save_records();
        self.changed();
        if let Some(path) = path {
            let _ = fs::remove_file(path);
        }
        let store = self.store.clone();
        let tag = tag_name(direction, id);
        self.runtime.spawn(async move {
            let _ = store.tags().delete(tag).await;
        });
        true
    }

    /// Tells `peer` that this phone gave up on the transfer of `hash`, on a task of its own, so that ending the
    /// transfer, which stops the task that was moving it, doesn't stop the telling.
    pub(crate) fn tell_cancelled(self: &Arc<Self>, peer: EndpointId, hash: Hash) {
        let shared = Arc::clone(self);
        self.runtime.spawn(async move {
            let mut address = shared.peer_address(peer);
            if let Some(connection) = send::dial(&shared, &mut address, offer::ALPN, CANCEL_ATTEMPTS).await {
                let _ = offer::request(&connection, &Request::Cancel { hash }).await;
            }
        });
    }

    /// Ends a transfer that arrived whole and was saved at `path`.
    pub(crate) fn received(&self, id: &str, path: PathBuf) {
        self.update(id, |transfer| {
            // The task that calls this still has the sender to tell, so it isn't stopped.
            transfer.task = None;
            transfer.finish(State::Done);
            transfer.path = Some(path);
        });
        self.save_records();
        self.changed();
    }

    /// An offer from `peer`: the transfer waits for the user, and the returned answer is theirs.
    pub(crate) fn offered(&self, peer: EndpointId, hash: Hash, file: FileInfo) -> oneshot::Receiver<bool> {
        let (sender, receiver) = oneshot::channel();
        let names = (peer, file.sender.clone());
        let mut transfer = Transfer::new(self.next_id(), Direction::Incoming, names, file, Some(hash));
        transfer.state = State::Offered;
        transfer.answer = Some(sender);
        self.add(transfer);
        receiver
    }

    /// The other side gave up on the transfer of `hash`.
    pub(crate) fn withdrawn(&self, peer: EndpointId, hash: Hash) {
        for direction in [Direction::Incoming, Direction::Outgoing] {
            if let Some(id) = self.find(peer, hash, direction) {
                self.end(&id, State::Cancelled);
            }
        }
    }

    /// The receiver has the whole file, so the sender's done.
    pub(crate) fn delivered(&self, peer: EndpointId, hash: Hash) {
        if let Some(id) = self.find(peer, hash, Direction::Outgoing) {
            self.end(&id, State::Done);
        }
    }

    /// Where `peer` can be dialed, as discovery last heard, watched for changes.
    pub(crate) fn peer_address(&self, peer: EndpointId) -> watch::Receiver<EndpointAddr> {
        lock(&self.peers)
            .entry(peer)
            .or_insert_with(|| watch::channel(EndpointAddr::new(peer)).0)
            .subscribe()
    }

    /// Updates where `peer` can be dialed.
    pub(crate) fn add_peer(&self, address: EndpointAddr) {
        let mut peers = lock(&self.peers);
        let Some(sender) = peers.get(&address.id) else {
            peers.insert(address.id, watch::channel(address).0);
            return;
        };
        sender.send_if_modified(|current| {
            if *current == address {
                return false;
            }
            *current = address;
            true
        });
    }

    /// Writes down the transfers that were accepted and haven't ended.
    fn save_records(&self) {
        let records: Vec<Record> = lock(&self.transfers)
            .iter()
            .filter(|transfer| matches!(transfer.state, State::Transferring | State::Paused))
            .filter_map(|transfer| {
                Some(Record {
                    id: transfer.id.clone(),
                    direction: transfer.direction,
                    peer: transfer.peer,
                    peer_name: transfer.peer_name.clone(),
                    accepted_at: transfer.accepted_at?,
                    hash: transfer.hash?,
                    file: transfer.file.clone(),
                    path: (transfer.direction == Direction::Outgoing)
                        .then(|| transfer.path.clone())
                        .flatten(),
                })
            })
            .collect();
        // ponytail: written on the caller's thread: a handful of records is a few hundred bytes.
        let _ = records::save(&self.records_path(), &records);
    }

    pub(crate) fn transfers_json(&self) -> String {
        self.is_pull_due.store(false, Ordering::SeqCst);
        let transfers = lock(&self.transfers);
        let snapshots: Vec<_> = transfers.iter().map(Transfer::snapshot).collect();
        serde_json::to_string(&snapshots).unwrap_or_default()
    }

    pub(crate) fn received_folder(&self, id: &str) -> PathBuf {
        self.folder.join("received").join(id)
    }
}

/// The endpoint, the store and the transfers, on a runtime of their own, so that networking, hashing and writing to
/// disk stay off the threads that call in.
pub(crate) struct Node {
    runtime: Runtime,
    shared: Arc<Shared>,
    router: Router,
}

impl Node {
    /// A node that keeps its key, its store and its transfers in `folder`.
    pub(crate) fn new(folder: &Path, listener: Listener) -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("iroh-send")
            .enable_all()
            .build()?;
        fs::create_dir_all(folder)?;
        let secret_key = load_secret_key(&folder.join("key"))?;
        let blobs_folder = folder.join("blobs");
        let store = runtime
            .block_on(FsStore::load_with_opts(
                blobs_folder.join("blobs.db"),
                Options {
                    gc: Some(GcConfig {
                        interval: GC_INTERVAL,
                        add_protected: None,
                    }),
                    ..Options::new(&blobs_folder)
                },
            ))
            .map_err(io::Error::other)?;
        let endpoint = runtime.block_on(bind(secret_key))?;
        let shared = Arc::new(Shared {
            endpoint: endpoint.clone(),
            store: store.clone(),
            runtime: runtime.handle().clone(),
            folder: folder.to_owned(),
            transfers: Mutex::default(),
            peers: Mutex::default(),
            listener,
            is_pull_due: AtomicBool::new(false),
            is_closing: AtomicBool::new(false),
            last_progress_notice: Mutex::new(Instant::now()),
            last_id: Mutex::new(0),
        });
        let (events, messages) = EventSender::channel(
            32,
            EventMask {
                // Only a phone something is being sent to may connect, and fetch only what it was offered.
                connected: ConnectMode::Intercept,
                get: RequestMode::InterceptLog,
                get_many: RequestMode::Disabled,
                push: RequestMode::Disabled,
                observe: ObserveMode::Disabled,
                throttle: ThrottleMode::None,
            },
        );
        // Before the router takes connections, so that a receiver dialing back at once finds its transfer.
        pick_up(&runtime, &shared, records::load(&shared.records_path()));
        let router = {
            let _context = runtime.enter();
            runtime.spawn(provider::watch(Arc::clone(&shared), messages));
            runtime.spawn(watch_addresses(Arc::clone(&shared)));
            runtime.spawn(watch_quiet_links(Arc::clone(&shared)));
            Router::builder(endpoint)
                .accept(iroh_blobs::ALPN, BlobsProtocol::new(&store, Some(events)))
                .accept(offer::ALPN, OfferProtocol(Arc::clone(&shared)))
                .spawn()
        };
        Ok(Self {
            runtime,
            shared,
            router,
        })
    }

    pub(crate) fn id(&self) -> EndpointId {
        self.shared.endpoint.id()
    }

    /// The UDP port the endpoint listens on, over IPv4.
    pub(crate) fn port(&self) -> u16 {
        self.shared
            .endpoint
            .bound_sockets()
            .iter()
            .find(|address| address.is_ipv4())
            .map_or(0, SocketAddr::port)
    }

    /// The addresses others can reach this node at, comma-separated, IPv4 first, short enough for a TXT record.
    /// Loopback and link-local addresses reach no other phone, so they're left out.
    pub(crate) fn advertised_addresses(&self) -> String {
        let mut addresses: Vec<SocketAddr> = self
            .shared
            .endpoint
            .addr()
            .ip_addrs()
            .copied()
            .filter(is_reachable_from_elsewhere)
            .collect();
        addresses.sort_by_key(SocketAddr::is_ipv6);
        let mut advertised = String::new();
        for address in addresses {
            let entry = address.to_string();
            let separator = usize::from(!advertised.is_empty());
            if advertised.len() + separator + entry.len() > MAX_ADVERTISED_LENGTH {
                break;
            }
            if separator == 1 {
                advertised.push(',');
            }
            advertised.push_str(&entry);
        }
        advertised
    }

    pub(crate) fn add_peer(&self, address: EndpointAddr) {
        if address.id != self.id() {
            self.shared.add_peer(address);
        }
    }

    /// Has the endpoint check its sockets and addresses, on the runtime, without waiting for it.
    pub(crate) fn network_changed(&self) {
        let shared = Arc::clone(&self.shared);
        self.runtime
            .spawn(async move { shared.endpoint.network_change().await });
    }

    /// Offers the file at `path` to `peer`, named `peer_name`, once it's hashed. The node takes the file over, and
    /// deletes it once the transfer ends.
    pub(crate) fn send(
        &self,
        (peer, peer_name): (EndpointId, String),
        path: PathBuf,
        mime_type: String,
        sender: String,
    ) -> String {
        let shared = &self.shared;
        let id = shared.next_id();
        let name = path
            .file_name()
            .map_or_else(|| "file".to_owned(), |name| name.to_string_lossy().into_owned());
        let file = FileInfo {
            name,
            size: 0,
            mime_type,
            sender,
        };
        let mut transfer = Transfer::new(id.clone(), Direction::Outgoing, (peer, peer_name), file, None);
        transfer.path = Some(path.clone());
        let task = self
            .runtime
            .spawn(send::send(Arc::clone(shared), id.clone(), peer, path));
        transfer.task = Some(task.abort_handle());
        shared.add(transfer);
        id
    }

    /// Accepts an offer: tells the sender, and starts fetching. Returns false if `id` isn't an offer waiting for an
    /// answer.
    pub(crate) fn accept(&self, id: &str) -> bool {
        let shared = &self.shared;
        let Some((answer, peer, hash, file)) = shared
            .update(id, |transfer| {
                if transfer.direction != Direction::Incoming || transfer.state != State::Offered {
                    return None;
                }
                Some((
                    transfer.answer.take()?,
                    transfer.peer,
                    transfer.hash?,
                    transfer.file.clone(),
                ))
            })
            .flatten()
        else {
            return false;
        };
        if answer.send(true).is_err() {
            // The sender withdrew the offer as it was accepted.
            shared.end(id, State::Cancelled);
            return false;
        }
        let task = self
            .runtime
            .spawn(receive::receive(Arc::clone(shared), id.to_owned(), peer, hash, file));
        shared.update(id, |transfer| transfer.task = Some(task.abort_handle()));
        shared.accepted(id);
        true
    }

    /// Declines an offer. Returns false if `id` isn't an offer waiting for an answer.
    pub(crate) fn decline(&self, id: &str) -> bool {
        let is_offer = self.shared.update(id, |transfer| {
            transfer.direction == Direction::Incoming && transfer.state == State::Offered
        });
        if is_offer != Some(true) {
            return false;
        }
        self.shared.end(id, State::Declined);
        true
    }

    /// Stops a transfer under way, and tells the other phone. Returns false if there's no such transfer, or it's over.
    pub(crate) fn cancel(&self, id: &str) -> bool {
        let shared = &self.shared;
        let Some((peer, hash, state)) = shared
            .update(id, |transfer| {
                (!transfer.state.is_finished()).then_some((transfer.peer, transfer.hash, transfer.state))
            })
            .flatten()
        else {
            return false;
        };
        shared.end(id, State::Cancelled);
        // An offer still waiting is withdrawn by its stream closing, and one being prepared was never sent.
        let (Some(hash), State::Transferring | State::Paused) = (hash, state) else {
            return true;
        };
        shared.tell_cancelled(peer, hash);
        true
    }

    /// Takes a transfer that's over off the list, and deletes what it received, if the app didn't move it elsewhere.
    /// Returns false if there's no such transfer, or it isn't over.
    pub(crate) fn forget(&self, id: &str) -> bool {
        let mut transfers = lock(&self.shared.transfers);
        let Some(index) = transfers
            .iter()
            .position(|transfer| transfer.id == id && transfer.state.is_finished())
        else {
            return false;
        };
        let transfer = transfers.remove(index);
        drop(transfers);
        if transfer.direction == Direction::Incoming {
            let _ = fs::remove_dir_all(self.shared.received_folder(id));
        }
        self.shared.changed();
        true
    }

    pub(crate) fn transfers_json(&self) -> String {
        self.shared.transfers_json()
    }

    /// Closes every connection, telling the other phones at once, and stops the runtime. Transfers under way pick up
    /// again from their records when a node opens the same folder. The listener isn't called once this returns.
    pub(crate) fn close(self) {
        let Self {
            runtime,
            shared,
            router,
        } = self;
        shared.is_closing.store(true, Ordering::SeqCst);
        runtime.block_on(async {
            let _ = router.shutdown().await;
            let _ = shared.store.shutdown().await;
        });
        runtime.shutdown_timeout(SHUTDOWN_TIMEOUT);
    }
}

/// Picks up the transfers the app was killed in the middle of, gives up those accepted more than a day ago, and lets go
/// of every other blob in the store.
fn pick_up(runtime: &Runtime, shared: &Arc<Shared>, records: Vec<Record>) {
    let mut kept = Vec::new();
    let mut kept_files = Vec::new();
    for record in records {
        if SystemTime::now()
            .duration_since(record.accepted_at)
            .is_ok_and(|age| age > ABANDON_AFTER)
        {
            if let Some(path) = record.path {
                let _ = fs::remove_file(path);
            }
            continue;
        }
        let names = (record.peer, record.peer_name);
        let mut transfer = Transfer::new(record.id, record.direction, names, record.file, Some(record.hash));
        // Cut by the app closing, which counts as a drop.
        transfer.resume();
        transfer.pause();
        transfer.accepted_at = Some(record.accepted_at);
        kept_files.extend(record.path.clone());
        transfer.path = record.path;
        // What reached the disk, shown from the first pull rather than once the receiver dials again.
        if transfer.direction == Direction::Incoming
            && let Ok(local) = runtime.block_on(shared.store.remote().local(HashAndFormat::raw(record.hash)))
        {
            transfer.rebase(local.local_bytes());
        }
        kept.push(tag_name(transfer.direction, &transfer.id));
        if transfer.direction == Direction::Incoming {
            let task = runtime.spawn(receive::receive(
                Arc::clone(shared),
                transfer.id.clone(),
                transfer.peer,
                record.hash,
                transfer.file.clone(),
            ));
            transfer.task = Some(task.abort_handle());
        }
        lock(&shared.transfers).push(transfer);
    }
    let store = shared.store.clone();
    runtime.block_on(async move {
        let Ok(tags) = store.tags().list().await else {
            return;
        };
        let names: Vec<_> = tags.filter_map(|tag| tag.ok().map(|tag| tag.name)).collect().await;
        for name in names {
            if !kept.iter().any(|kept| kept.as_bytes() == name.0.as_ref()) {
                let _ = store.tags().delete(name).await;
            }
        }
    });
    // Whatever the last run had received and the app didn't take is gone with it.
    let _ = fs::remove_dir_all(shared.folder.join("received"));
    delete_unsent(&shared.folder.join("outgoing"), &kept_files);
    // Without the transfers given up.
    shared.save_records();
}

/// Deletes what the app put in `folder` to send and never sent, or sent and gave up on: every folder in it but those
/// that hold a file in `kept`.
fn delete_unsent(folder: &Path, kept: &[PathBuf]) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if !kept.iter().any(|file| file.starts_with(&path)) {
            let _ = fs::remove_dir_all(&path).or_else(|_| fs::remove_file(&path));
        }
    }
}

/// The tag that keeps a transfer's blob in the store, which the next garbage collection deletes once it's gone.
pub(crate) fn tag_name(direction: Direction, id: &str) -> String {
    match direction {
        Direction::Incoming => format!("incoming/{id}"),
        Direction::Outgoing => format!("outgoing/{id}"),
    }
}

/// The node's key, made the first time, so the phone keeps its endpoint id: a transfer cut by the app being killed
/// picks up again only with the same phone at each end.
fn load_secret_key(path: &Path) -> io::Result<SecretKey> {
    if let Ok(bytes) = fs::read(path)
        && let Ok(bytes) = <[u8; 32]>::try_from(bytes.as_slice())
    {
        return Ok(SecretKey::from_bytes(&bytes));
    }
    let key = SecretKey::generate();
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, key.to_bytes())?;
    fs::rename(&temporary, path)?;
    Ok(key)
}

async fn bind(secret_key: SecretKey) -> io::Result<Endpoint> {
    let idle_timeout = IdleTimeout::try_from(IDLE_TIMEOUT).map_err(io::Error::other)?;
    let transport = QuicTransportConfig::builder()
        .keep_alive_interval(KEEP_ALIVE_INTERVAL)
        .max_idle_timeout(Some(idle_timeout))
        .build();
    // The minimal preset sets only the TLS provider: no relays and no address lookup, so nothing leaves the local
    // network.
    Endpoint::builder(presets::Minimal)
        .secret_key(secret_key)
        .transport_config(transport)
        .bind()
        .await
        .map_err(io::Error::other)
}

/// Tells the listener of the transfers under way every second, bytes moving or not: a link that died is noticed only
/// at the idle timeout, and until then nothing else would tell the UI that the speed it shows is gone.
async fn watch_quiet_links(shared: Arc<Shared>) {
    let mut ticks = tokio::time::interval(QUIET_NOTICE_INTERVAL);
    loop {
        ticks.tick().await;
        let is_moving = lock(&shared.transfers)
            .iter()
            .any(|transfer| transfer.state == State::Transferring);
        if is_moving {
            shared.changed();
        }
    }
}

/// Tells the listener whenever the endpoint's addresses change, as they do when a phone joins another network.
async fn watch_addresses(shared: Arc<Shared>) {
    let mut watcher = shared.endpoint.watch_addr();
    while watcher.updated().await.is_ok() {
        shared.listener.tell(IrohSendEvent::Addresses);
    }
}

fn is_reachable_from_elsewhere(address: &SocketAddr) -> bool {
    let ip = address.ip();
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    match ip {
        std::net::IpAddr::V4(ip) => !ip.is_link_local(),
        std::net::IpAddr::V6(ip) => !ip.is_unicast_link_local(),
    }
}

/// Locks a mutex, carrying on if a thread panicked while holding it: nothing here is left half-changed by a panic.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
