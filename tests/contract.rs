//! The C functions' contract, as Swift and Kotlin use it: two nodes on this machine, linked over loopback as service
//! discovery would link two phones, sending files to each other.

use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::{Duration, Instant};

use iroh_send_core::{
    IrohSendNode, IrohSendString, iroh_send_node_accept, iroh_send_node_add_peer, iroh_send_node_create,
    iroh_send_node_decline, iroh_send_node_destroy, iroh_send_node_id, iroh_send_node_port, iroh_send_node_send,
    iroh_send_node_transfers, iroh_send_string_free,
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
        let (id, address) = (other.id(), other.loopback());
        // SAFETY: a live node, and strings that outlive the call.
        let is_added =
            unsafe { iroh_send_node_add_peer(self.0, id.as_ptr(), id.len(), address.as_ptr(), address.len()) };
        assert!(is_added, "the peer's id and address parse");
    }

    fn send(&self, to: &Node, path: &Path) -> String {
        let (peer, path, mime_type, sender) =
            (to.id(), path.to_str().expect("a UTF-8 path"), "video/mp4", "Test phone");
        // SAFETY: a live node, and strings that outlive the call.
        let id = take(unsafe {
            iroh_send_node_send(
                self.0,
                peer.as_ptr(),
                peer.len(),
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
    let mut writer = BufWriter::new(File::create(path).expect("a file"));
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut written = 0;
    while written < size {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let bytes = state.to_le_bytes();
        let count = usize::try_from((size - written).min(8)).expect("at most 8");
        writer.write_all(&bytes[..count]).expect("written");
        written += 8;
    }
    writer.flush().expect("flushed");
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
    assert_eq!(offer["mimeType"], "video/mp4");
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
    sender.wait_for_state("OUTGOING", "DONE");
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
    let copy = folder.join("big.bin");
    fs::copy(&original, &copy).expect("copied");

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
    sender.meet(&receiver);
    // The sender may come back on another port, and discovery says so.
    receiver.meet(&sender);

    let arrived = receiver.wait_for_state("INCOMING", "DONE");
    assert!(same_contents(
        &original,
        Path::new(arrived["path"].as_str().expect("a path"))
    ));
    sender.wait_for_state("OUTGOING", "DONE");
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
