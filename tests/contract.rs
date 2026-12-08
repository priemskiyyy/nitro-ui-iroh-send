//! The C functions' contract, as Swift and Kotlin use it: two nodes on this machine, linked over loopback as service
//! discovery would link two phones, sending files to each other.

use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use iroh_send_core::{
    IrohSendEvent, IrohSendNode, IrohSendString, iroh_send_node_accept, iroh_send_node_add_peer, iroh_send_node_cancel,
    iroh_send_node_create, iroh_send_node_decline, iroh_send_node_destroy, iroh_send_node_id, iroh_send_node_port,
    iroh_send_node_send, iroh_send_node_transfers, iroh_send_string_free,
};
use serde_json::Value;

const MEGABYTE: u64 = 1024 * 1024;

/// How long a step may take before a test fails. Loopback moves hundreds of megabytes a second.
const STEP_TIMEOUT: Duration = Duration::from_secs(60);

/// A node, destroyed when it's dropped.
struct Node(*mut IrohSendNode);

impl Node {
    fn open(folder: &Path) -> Self {
        let folder = folder.to_str().expect("a UTF-8 path");
        // SAFETY: the folder's bytes outlive the call, and there's no listener.
        let node = unsafe { iroh_send_node_create(folder.as_ptr(), folder.len(), None, ptr::null_mut()) };
        assert!(!node.is_null(), "the node opens");
        Self(node)
    }

    /// A node that counts in `told` the times it tells its listener the transfers changed. `told` has to outlive it.
    fn open_counting(folder: &Path, told: &AtomicUsize) -> Self {
        let folder = folder.to_str().expect("a UTF-8 path");
        let context = ptr::from_ref(told).cast_mut().cast::<c_void>();
        // SAFETY: the folder's bytes outlive the call, and the counter the node and its threads.
        let node =
            unsafe { iroh_send_node_create(folder.as_ptr(), folder.len(), Some(count_transfer_changes), context) };
        assert!(!node.is_null(), "the node opens");
        Self(node)
    }

    fn id(&self) -> String {
        // SAFETY: a live node.
        take(unsafe { iroh_send_node_id(self.0) })
    }

    fn loopback(&self) -> String {
        // SAFETY: a live node.
        format!("127.0.0.1:{}", unsafe { iroh_send_node_port(self.0) })
    }

    /// Tells this node where `other` is, as discovery would.
    fn meet(&self, other: &Node) {
        self.meet_at(&other.id(), &other.loopback());
    }

    fn meet_at(&self, id: &str, address: &str) {
        // SAFETY: a live node, and strings that outlive the call.
        let is_added =
            unsafe { iroh_send_node_add_peer(self.0, id.as_ptr(), id.len(), address.as_ptr(), address.len()) };
        assert!(is_added, "the peer's id and address parse");
    }

    fn send(&self, to: &Node, path: &Path) -> String {
        self.send_to(&to.id(), path)
    }

    fn send_to(&self, peer: &str, path: &Path) -> String {
        let (path, mime_type, sender) = (path.to_str().expect("a UTF-8 path"), "video/mp4", "Test phone");
        let peer_name = "Receiving phone";
        // SAFETY: a live node, and strings that outlive the call.
        let id = take(unsafe {
            iroh_send_node_send(
                self.0,
                peer.as_ptr(),
                peer.len(),
                peer_name.as_ptr(),
                peer_name.len(),
                path.as_ptr(),
                path.len(),
                mime_type.as_ptr(),
                mime_type.len(),
                sender.as_ptr(),
                sender.len(),
            )
        });
        assert!(!id.is_empty(), "the send is taken");
        id
    }

    fn accept(&self, id: &str) -> bool {
        // SAFETY: a live node, and a string that outlives the call.
        unsafe { iroh_send_node_accept(self.0, id.as_ptr(), id.len()) }
    }

    fn decline(&self, id: &str) -> bool {
        // SAFETY: a live node, and a string that outlives the call.
        unsafe { iroh_send_node_decline(self.0, id.as_ptr(), id.len()) }
    }

    fn cancel(&self, id: &str) -> bool {
        // SAFETY: a live node, and a string that outlives the call.
        unsafe { iroh_send_node_cancel(self.0, id.as_ptr(), id.len()) }
    }

    fn transfers(&self) -> Vec<Value> {
        // SAFETY: a live node.
        let json = take(unsafe { iroh_send_node_transfers(self.0) });
        serde_json::from_str(&json).expect("the transfers are JSON")
    }

    /// Waits for a transfer that `matches`, and returns it.
    fn wait_for(&self, description: &str, matches: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + STEP_TIMEOUT;
        loop {
            if let Some(transfer) = self.transfers().into_iter().find(&matches) {
                return transfer;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {description}: {:?}",
                self.transfers()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn wait_for_state(&self, direction: &str, state: &str) -> Value {
        self.wait_for(&format!("an {direction} transfer {state}"), |transfer| {
            transfer["direction"] == direction && transfer["state"] == state
        })
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        // SAFETY: the node came from `iroh_send_node_create` and isn't used again.
        unsafe { iroh_send_node_destroy(self.0) };
    }
}

fn take(string: IrohSendString) -> String {
    let text = if string.length == 0 {
        String::new()
    } else {
        // SAFETY: Rust returned this many bytes at this pointer.
        String::from_utf8(unsafe { std::slice::from_raw_parts(string.data, string.length) }.to_vec()).expect("UTF-8")
    };
    // SAFETY: the string came from a node, and isn't freed again.
    unsafe { iroh_send_string_free(string) };
    text
}

/// A folder of its own for each test, deleted after it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("iroh-send-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a temporary folder");
        Self(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A file of `size` bytes that don't repeat, so that a byte out of place shows.
fn write_file(path: &Path, size: u64) {
    let mut file = File::create(path).expect("a file");
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut buffer = vec![0; 1 << 20];
    let mut written = 0;
    while written < size {
        for word in buffer.as_chunks_mut::<8>().0 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *word = state.to_le_bytes();
        }
        let count = usize::try_from((size - written).min(1 << 20)).expect("at most a megabyte");
        file.write_all(&buffer[..count]).expect("written");
        written += 1 << 20;
    }
}

fn same_contents(first: &Path, second: &Path) -> bool {
    let (mut first, mut second) = (File::open(first).expect("opens"), File::open(second).expect("opens"));
    let (mut first_buffer, mut second_buffer) = (vec![0; 1 << 20], vec![0; 1 << 20]);
    loop {
        let first_count = first.read(&mut first_buffer).expect("reads");
        let mut second_count = 0;
        while second_count < first_count {
            let count = second
                .read(&mut second_buffer[second_count..first_count])
                .expect("reads");
            if count == 0 {
                return false;
            }
            second_count += count;
        }
        if first_count == 0 {
            return second.read(&mut second_buffer).expect("reads") == 0;
        }
        if first_buffer[..first_count] != second_buffer[..first_count] {
            return false;
        }
    }
}

/// Waits for the node to delete a file it took over, which it does as the transfer ends.
fn wait_until_deleted(path: &Path) {
    let deadline = Instant::now() + STEP_TIMEOUT;
    while path.exists() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {} to be deleted",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn bytes_of(transfer: &Value) -> u64 {
    transfer["bytes"].as_u64().expect("bytes")
}

fn number_of(transfer: &Value, key: &str) -> u64 {
    transfer[key]
        .as_u64()
        .unwrap_or_else(|| panic!("a number at {key}: {transfer}"))
}

/// Moves the acceptance of every transfer the node in `folder` wrote down back by `age`, as if that long had passed
/// since: a test can't wait a day.
fn backdate_records(folder: &Path, age: Duration) {
    let path = folder.join("transfers.json");
    let mut records: Value = serde_json::from_slice(&fs::read(&path).expect("records")).expect("JSON");
    for record in records.as_array_mut().expect("an array") {
        let seconds = &mut record["acceptedAt"]["secs_since_epoch"];
        *seconds = Value::from(seconds.as_u64().expect("seconds") - age.as_secs());
    }
    fs::write(&path, serde_json::to_vec(&records).expect("JSON")).expect("written");
}

/// Waits for garbage collection to delete every blob in the store of the node in `folder`.
fn wait_until_store_is_empty(folder: &Path) {
    let data = folder.join("blobs/data");
    let deadline = Instant::now() + STEP_TIMEOUT;
    loop {
        let left: Vec<_> = fs::read_dir(&data)
            .map(|entries| entries.filter_map(Result::ok).map(|entry| entry.file_name()).collect())
            .unwrap_or_default();
        if left.is_empty() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for the store to empty: {left:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_file_arrives_whole_and_the_sender_lets_its_copy_go() {
    let folder = Folder::new("whole");
    let (sender, receiver) = (Node::open(&folder.join("sender")), Node::open(&folder.join("receiver")));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let original = folder.join("original.mp4");
    write_file(&original, 24 * MEGABYTE + 5);
    let copy = folder.join("clip.mp4");
    fs::copy(&original, &copy).expect("copied");

    sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    assert_eq!(offer["name"], "clip.mp4");
    assert_eq!(offer["size"], 24 * MEGABYTE + 5);
    assert_eq!(offer["sender"], "Test phone");
    assert_eq!(
        offer["peerName"], "Test phone",
        "the receiver knows the sender by the name it sent"
    );
    assert_eq!(offer["mimeType"], "video/mp4");
    let sent = sender.wait_for_state("OUTGOING", "OFFERED");
    assert_eq!(
        sent["peerName"], "Receiving phone",
        "the sender knows the receiver by the name discovery found"
    );
    assert!(receiver.accept(offer["id"].as_str().expect("an id")));

    let arrived = receiver.wait_for_state("INCOMING", "DONE");
    let path = PathBuf::from(arrived["path"].as_str().expect("a path"));
    assert_eq!(path.file_name().and_then(|name| name.to_str()), Some("clip.mp4"));
    assert!(same_contents(&original, &path), "the received file is the sent one");
    sender.wait_for_state("OUTGOING", "DONE");
    assert!(
        !copy.exists(),
        "the sender deletes its copy once the receiver has the whole file"
    );
}

#[test]
fn a_transfer_picks_up_where_it_stopped_after_the_receiving_app_is_closed_halfway() {
    let folder = Folder::new("receiver-closed");
    let sender = Node::open(&folder.join("sender"));
    let mut receiver = Node::open(&folder.join("receiver"));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let size = 512 * MEGABYTE;
    let original = folder.join("original.bin");
    write_file(&original, size);
    let copy = folder.join("big.bin");
    fs::copy(&original, &copy).expect("copied");

    sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    assert!(receiver.accept(offer["id"].as_str().expect("an id")));
    receiver.wait_for("a quarter of the file", |transfer| {
        transfer["direction"] == "INCOMING" && bytes_of(transfer) >= size / 4
    });
    let receiver_id = receiver.id();
    drop(receiver);

    receiver = Node::open(&folder.join("receiver"));
    assert_eq!(receiver.id(), receiver_id, "the phone keeps its id");
    let picked_up = receiver.wait_for("the transfer picked up", |transfer| transfer["direction"] == "INCOMING");
    assert_eq!(
        picked_up["state"], "PAUSED",
        "it waits for the sender until discovery finds it"
    );
    let kept = bytes_of(&picked_up);
    assert!(kept >= size / 4, "what reached the disk is kept: {kept} bytes");
    assert!(kept < size, "the test closed the app halfway, not after the end");
    receiver.meet(&sender);

    let arrived = receiver.wait_for_state("INCOMING", "DONE");
    assert!(same_contents(
        &original,
        Path::new(arrived["path"].as_str().expect("a path"))
    ));
    assert_eq!(number_of(&arrived, "drops"), 1, "closing the app counts as a drop");
    assert_eq!(
        number_of(&arrived, "movedBytes"),
        size - kept,
        "what was on the disk already doesn't count as moved, or the speed would come out too high"
    );
    sender.wait_for_state("OUTGOING", "DONE");
}

#[test]
fn the_time_a_transfer_was_paused_counts_in_neither_its_time_nor_its_speed() {
    let folder = Folder::new("paused-time");
    let mut sender = Node::open(&folder.join("sender"));
    let receiver = Node::open(&folder.join("receiver"));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let size = 256 * MEGABYTE;
    let copy = folder.join("big.bin");
    write_file(&copy, size);

    sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    let accepted_at = Instant::now();
    assert!(receiver.accept(offer["id"].as_str().expect("an id")));
    receiver.wait_for("a quarter of the file", |transfer| {
        transfer["direction"] == "INCOMING" && bytes_of(transfer) >= size / 4
    });
    drop(sender);
    receiver.wait_for_state("INCOMING", "PAUSED");
    let pause = Duration::from_secs(2);
    std::thread::sleep(pause);
    sender = Node::open(&folder.join("sender"));
    sender.meet(&receiver);
    receiver.meet(&sender);

    let arrived = receiver.wait_for_state("INCOMING", "DONE");
    let elapsed = accepted_at.elapsed();
    let moving = Duration::from_millis(number_of(&arrived, "movingMilliseconds"));
    assert!(
        moving + pause <= elapsed,
        "the pause isn't counted: {moving:?} moving in {elapsed:?}"
    );
    assert_eq!(number_of(&arrived, "drops"), 1);
}

/// Where a receiving phone in a process of its own finds its folder and the sender.
const RECEIVER_FOLDER: &str = "IROH_SEND_RECEIVER_FOLDER";
const SENDER_ID: &str = "IROH_SEND_SENDER_ID";
const SENDER_ADDRESS: &str = "IROH_SEND_SENDER_ADDRESS";

/// A receiving phone's process, killed when it's dropped, so that a test that fails leaves none running.
struct ReceivingPhone(Child);

impl Drop for ReceivingPhone {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the receiving phone `test` in a process of its own, in `folder`, and returns it with its id and address,
/// once it says them.
fn start_receiving_phone(test: &str, folder: &Path, sender: &Node) -> (ReceivingPhone, String, String) {
    let process = ReceivingPhone(
        Command::new(std::env::current_exe().expect("the test binary"))
            .args([test, "--exact", "--ignored", "--nocapture"])
            .env(RECEIVER_FOLDER, folder)
            .env(SENDER_ID, sender.id())
            .env(SENDER_ADDRESS, sender.loopback())
            .stdout(Stdio::null())
            .spawn()
            .expect("the receiving phone starts"),
    );
    let address_file = folder.join("address");
    let deadline = Instant::now() + STEP_TIMEOUT;
    loop {
        if let Some((id, address)) = fs::read_to_string(&address_file).ok().and_then(|text| {
            text.split_once(' ')
                .map(|(id, address)| (id.to_owned(), address.to_owned()))
        }) {
            return (process, id, address);
        }
        assert!(Instant::now() < deadline, "the receiving phone never said where it is");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The receiving phone's side of `start_receiving_phone`: opens a node, says where it is, and accepts the first offer.
/// None when the test runs on its own, not started by another.
fn open_receiving_phone() -> Option<(Node, PathBuf)> {
    let (Ok(folder), Ok(sender_id), Ok(sender_address)) = (
        std::env::var(RECEIVER_FOLDER),
        std::env::var(SENDER_ID),
        std::env::var(SENDER_ADDRESS),
    ) else {
        return None;
    };
    let folder = PathBuf::from(folder);
    let receiver = Node::open(&folder);
    receiver.meet_at(&sender_id, &sender_address);
    let address = format!("{} {}", receiver.id(), receiver.loopback());
    let temporary = folder.join("address.tmp");
    fs::write(&temporary, address).expect("written");
    fs::rename(&temporary, folder.join("address")).expect("renamed");
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    assert!(receiver.accept(offer["id"].as_str().expect("an id")));
    Some((receiver, folder))
}

#[test]
fn a_receiver_killed_and_back_before_the_sender_noticed_counts_as_a_drop_and_its_absence_as_no_time() {
    let folder = Folder::new("receiver-killed");
    let sender = Node::open(&folder.join("sender"));
    let receiver_folder = folder.join("receiver");
    // A process of its own, so that it dies as an app the system kills does, without closing its connections: the
    // sender hears nothing until the idle timeout, seconds later.
    let (mut receiver_process, id, address) = start_receiving_phone("receiving_phone", &receiver_folder, &sender);
    sender.meet_at(&id, &address);
    let size = 1024 * MEGABYTE;
    let copy = folder.join("big.bin");
    write_file(&copy, size);

    sender.send_to(&id, &copy);
    sender.wait_for_state("OUTGOING", "TRANSFERRING");
    let accepted_at = Instant::now();
    sender.wait_for("a quarter of the file", |transfer| bytes_of(transfer) >= size / 4);
    receiver_process.0.kill().expect("killed");
    receiver_process.0.wait().expect("ended");
    let absence = Duration::from_secs(2);
    std::thread::sleep(absence);
    let receiver = Node::open(&receiver_folder);
    receiver.meet(&sender);
    sender.meet(&receiver);

    // The old link dies unnoticed for a few seconds more, while the new one carries the rest.
    let done = sender.wait_for("the file sent, never paused meanwhile", |transfer| {
        assert_ne!(
            transfer["state"], "PAUSED",
            "the old link's end doesn't pause the new one: {transfer}"
        );
        transfer["state"] == "DONE"
    });
    let elapsed = accepted_at.elapsed();
    let moving = Duration::from_millis(number_of(&done, "movingMilliseconds"));
    assert_eq!(number_of(&done, "drops"), 1, "the sender counts the drop it never saw");
    assert!(
        moving + absence <= elapsed,
        "the receiver's absence isn't counted as moving: {moving:?} moving in {elapsed:?}"
    );
}

#[test]
fn a_transfer_whose_link_went_quiet_tells_the_app_so_before_the_link_is_given_up_on() {
    let folder = Folder::new("quiet-link");
    let told = AtomicUsize::new(0);
    let sender = Node::open_counting(&folder.join("sender"), &told);
    let (mut receiver_process, id, address) =
        start_receiving_phone("receiving_phone", &folder.join("receiver"), &sender);
    sender.meet_at(&id, &address);
    let size = 1024 * MEGABYTE;
    let copy = folder.join("big.bin");
    write_file(&copy, size);

    sender.send_to(&id, &copy);
    sender.wait_for_state("OUTGOING", "TRANSFERRING");
    sender.wait_for("a quarter of the file", |transfer| bytes_of(transfer) >= size / 4);
    receiver_process.0.kill().expect("killed");
    receiver_process.0.wait().expect("ended");
    // Past the speed's window, so that what was still on its way when the receiver died has landed.
    std::thread::sleep(Duration::from_millis(2200));
    sender.transfers();
    let before = told.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(1300));

    let quiet = sender.wait_for("the transfer", |transfer| transfer["direction"] == "OUTGOING");
    assert_eq!(
        quiet["state"], "TRANSFERRING",
        "the idle timeout hasn't given up on the link yet: {quiet}"
    );
    assert_eq!(number_of(&quiet, "bytesPerSecond"), 0, "nothing moved for seconds");
    assert!(
        told.load(Ordering::SeqCst) > before,
        "the app was told, so it stops showing the speed it had before the link went quiet"
    );
}

/// Counts the times a node tells its listener the transfers changed, in the `AtomicUsize` that `context` points to.
unsafe extern "C" fn count_transfer_changes(context: *mut c_void, event: IrohSendEvent) {
    if event == IrohSendEvent::Transfers {
        // SAFETY: the context is the counter `Node::open_counting` was given, which outlives the node.
        let told = unsafe { &*context.cast::<AtomicUsize>() };
        told.fetch_add(1, Ordering::SeqCst);
    }
}

/// The receiving phone of the tests above, in a process of its own, which they kill.
#[test]
#[ignore = "run by the tests that kill a receiving phone"]
fn receiving_phone() {
    let Some(_receiver) = open_receiving_phone() else {
        return;
    };
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// The most a file the receiving phone of the next test writes may hold, as if its disk filled up there.
const ROOM: u64 = 32 * MEGABYTE;

#[test]
fn a_receiver_whose_disk_fills_up_fails_the_transfer_and_the_sender_lets_its_copy_go() {
    let folder = Folder::new("out-of-room");
    let sender = Node::open(&folder.join("sender"));
    let receiver_folder = folder.join("receiver");
    let (mut receiver_process, id, address) =
        start_receiving_phone("receiving_phone_with_little_room", &receiver_folder, &sender);
    sender.meet_at(&id, &address);
    let copy = folder.join("big.bin");
    write_file(&copy, 4 * ROOM);

    sender.send_to(&id, &copy);
    let ended_file = receiver_folder.join("ended");
    let deadline = Instant::now() + STEP_TIMEOUT;
    let ended = loop {
        if let Ok(state) = fs::read_to_string(&ended_file) {
            break state;
        }
        if let Ok(Some(status)) = receiver_process.0.try_wait() {
            panic!("the receiving phone ended without the transfer ending: {status}");
        }
        assert!(
            Instant::now() < deadline,
            "the transfer never ended on the receiving phone"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(
        ended, "FAILED",
        "a full disk fails the transfer rather than waiting for room forever"
    );
    sender.wait_for_state("OUTGOING", "CANCELLED");
    wait_until_deleted(&copy);
}

/// The receiving phone of the test above, which can't write a file past `ROOM`.
#[test]
#[ignore = "run by a_receiver_whose_disk_fills_up_fails_the_transfer_and_the_sender_lets_its_copy_go"]
fn receiving_phone_with_little_room() {
    if std::env::var(RECEIVER_FOLDER).is_err() {
        return;
    }
    // A write past the limit then fails as one to a full disk does, rather than killing the process.
    // SAFETY: ignoring a signal installs no handler, and no other thread is changing signal dispositions.
    unsafe { libc::signal(libc::SIGXFSZ, libc::SIG_IGN) };
    let limit = libc::rlimit {
        rlim_cur: ROOM,
        rlim_max: libc::RLIM_INFINITY,
    };
    // SAFETY: a valid limit, which outlives the call.
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_FSIZE, &raw const limit) }, 0);
    let Some((receiver, folder)) = open_receiving_phone() else {
        return;
    };
    let ended = receiver.wait_for("the transfer ended", |transfer| {
        transfer["direction"] == "INCOMING"
            && transfer["state"] != "OFFERED"
            && transfer["state"] != "TRANSFERRING"
            && transfer["state"] != "PAUSED"
    });
    fs::write(folder.join("ended"), ended["state"].as_str().expect("a state")).expect("written");
    // Stays open, so the receiver can tell the sender, until the test that started it ends it.
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[test]
fn a_transfer_left_unfinished_for_a_day_is_given_up_and_its_data_deleted() {
    let folder = Folder::new("abandoned");
    let (sender_folder, receiver_folder) = (folder.join("sender"), folder.join("receiver"));
    let (sender, receiver) = (Node::open(&sender_folder), Node::open(&receiver_folder));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let size = 256 * MEGABYTE;
    let copy = folder.join("big.bin");
    write_file(&copy, size);

    sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    assert!(receiver.accept(offer["id"].as_str().expect("an id")));
    receiver.wait_for("a quarter of the file", |transfer| {
        transfer["direction"] == "INCOMING" && bytes_of(transfer) >= size / 4
    });
    drop((sender, receiver));
    let a_day_and_more = Duration::from_hours(25);
    backdate_records(&sender_folder, a_day_and_more);
    backdate_records(&receiver_folder, a_day_and_more);

    let (sender, receiver) = (Node::open(&sender_folder), Node::open(&receiver_folder));
    assert!(sender.transfers().is_empty(), "the sender gave up");
    assert!(receiver.transfers().is_empty(), "the receiver gave up");
    assert!(!copy.exists(), "the sender deleted its copy");
    wait_until_store_is_empty(&receiver_folder);
}

#[test]
fn a_transfer_picks_up_where_it_stopped_after_the_sending_app_is_closed_halfway() {
    let folder = Folder::new("sender-closed");
    let mut sender = Node::open(&folder.join("sender"));
    let receiver = Node::open(&folder.join("receiver"));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let size = 512 * MEGABYTE;
    let original = folder.join("original.bin");
    write_file(&original, size);
    // Where the app puts what it picks, which the node cleans up after.
    let picked = folder.join("sender/outgoing/sent");
    fs::create_dir_all(&picked).expect("a folder");
    let copy = picked.join("big.bin");
    fs::copy(&original, &copy).expect("copied");
    let unsent = folder.join("sender/outgoing/unsent");
    fs::create_dir_all(&unsent).expect("a folder");
    write_file(&unsent.join("never-sent.mov"), MEGABYTE);

    sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    assert!(receiver.accept(offer["id"].as_str().expect("an id")));
    receiver.wait_for("a quarter of the file", |transfer| {
        transfer["direction"] == "INCOMING" && bytes_of(transfer) >= size / 4
    });
    drop(sender);

    let paused = receiver.wait_for_state("INCOMING", "PAUSED");
    assert!(
        bytes_of(&paused) < size,
        "the test closed the app halfway, not after the end"
    );
    sender = Node::open(&folder.join("sender"));
    let picked_up = sender.wait_for("the transfer picked up", |transfer| transfer["direction"] == "OUTGOING");
    assert_eq!(picked_up["state"], "PAUSED");
    assert!(
        !unsent.exists(),
        "a file picked and never sent is gone once the app opens again"
    );
    sender.meet(&receiver);
    // The sender may come back on another port, and discovery says so.
    receiver.meet(&sender);

    let arrived = receiver.wait_for_state("INCOMING", "DONE");
    assert!(same_contents(
        &original,
        Path::new(arrived["path"].as_str().expect("a path"))
    ));
    let sent = sender.wait_for_state("OUTGOING", "DONE");
    let moved = sent["movedBytes"].as_u64().expect("moved bytes");
    // A chunk group the receiver had only part of goes again, so a little more than what it lacked may cross.
    assert!(
        moved <= size - bytes_of(&paused) + MEGABYTE,
        "the sender counts what it sent after opening again, not what the receiver had already: {moved} bytes"
    );
    wait_until_deleted(&copy);
}

#[test]
fn a_file_changed_after_it_was_offered_never_arrives() {
    let folder = Folder::new("corrupt");
    let (sender, receiver) = (Node::open(&folder.join("sender")), Node::open(&folder.join("receiver")));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let copy = folder.join("clip.mp4");
    write_file(&copy, 8 * MEGABYTE);

    sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    // One byte flipped in the middle of the file, after the sender hashed it.
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&copy)
        .expect("opens");
    file.seek(SeekFrom::Start(4 * MEGABYTE)).expect("seeks");
    let mut byte = [0];
    file.read_exact(&mut byte).expect("reads");
    file.seek(SeekFrom::Start(4 * MEGABYTE)).expect("seeks");
    file.write_all(&[byte[0] ^ 1]).expect("writes");
    drop(file);
    let id = offer["id"].as_str().expect("an id");
    assert!(receiver.accept(id));

    let failed = receiver.wait_for_state("INCOMING", "FAILED");
    assert!(failed["path"].is_null(), "nothing is saved");
    assert!(
        bytes_of(&failed) <= 4 * MEGABYTE,
        "nothing past the changed byte arrived"
    );
    assert!(!folder.join("receiver/received").join(id).exists());
    sender.wait_for_state("OUTGOING", "CANCELLED");
    wait_until_deleted(&copy);
}

#[test]
fn a_declined_offer_ends_on_both_phones_and_the_sender_lets_its_copy_go() {
    let folder = Folder::new("declined");
    let (sender, receiver) = (Node::open(&folder.join("sender")), Node::open(&folder.join("receiver")));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let copy = folder.join("clip.mp4");
    write_file(&copy, MEGABYTE);

    sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    let id = offer["id"].as_str().expect("an id");
    assert!(receiver.decline(id));
    assert!(!receiver.accept(id), "a declined offer can't be accepted");

    receiver.wait_for_state("INCOMING", "DECLINED");
    sender.wait_for_state("OUTGOING", "DECLINED");
    wait_until_deleted(&copy);
}

#[test]
fn a_transfer_the_sender_cancelled_while_the_receiving_app_was_closed_ends_as_cancelled_when_it_opens_again() {
    let folder = Folder::new("cancelled-while-away");
    let mut sender = Node::open(&folder.join("sender"));
    let mut receiver = Node::open(&folder.join("receiver"));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let size = 256 * MEGABYTE;
    let copy = folder.join("big.bin");
    write_file(&copy, size);

    let id = sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    assert!(receiver.accept(offer["id"].as_str().expect("an id")));
    receiver.wait_for("a quarter of the file", |transfer| {
        transfer["direction"] == "INCOMING" && bytes_of(transfer) >= size / 4
    });
    drop(receiver);
    sender.wait_for_state("OUTGOING", "PAUSED");
    assert!(sender.cancel(&id));
    // Closed and opened again, so that the sender's notice of the cancel, which can't reach the receiver, is given up:
    // the receiver learns of it only from the sender refusing to send the rest.
    drop(sender);
    sender = Node::open(&folder.join("sender"));
    receiver = Node::open(&folder.join("receiver"));
    receiver.wait_for_state("INCOMING", "PAUSED");
    receiver.meet(&sender);

    let ended = receiver.wait_for("the transfer ended", |transfer| {
        transfer["direction"] == "INCOMING" && transfer["state"] != "PAUSED" && transfer["state"] != "TRANSFERRING"
    });
    assert_eq!(ended["state"], "CANCELLED", "the receiver says what happened: {ended}");
    wait_until_deleted(&copy);
}

#[test]
fn a_transfer_accepted_as_the_receiving_app_closes_picks_up_when_it_opens_again() {
    let folder = Folder::new("closed-as-accepted");
    let sender = Node::open(&folder.join("sender"));
    let mut receiver = Node::open(&folder.join("receiver"));
    sender.meet(&receiver);
    receiver.meet(&sender);
    let size = 256 * MEGABYTE;
    let copy = folder.join("big.bin");
    write_file(&copy, size);

    sender.send(&receiver, &copy);
    let offer = receiver.wait_for_state("INCOMING", "OFFERED");
    assert!(receiver.accept(offer["id"].as_str().expect("an id")));
    // Closed at once, while the fetch is starting: closing shuts the store down under it.
    drop(receiver);
    receiver = Node::open(&folder.join("receiver"));
    assert!(
        receiver
            .transfers()
            .iter()
            .any(|transfer| transfer["direction"] == "INCOMING"),
        "the transfer is picked up, not given up as the app closed"
    );
    receiver.meet(&sender);

    receiver.wait_for_state("INCOMING", "DONE");
    sender.wait_for_state("OUTGOING", "DONE");
}
