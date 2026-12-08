//! A transfer, as both phones track it, and the JSON the UI pulls to show it.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use iroh::EndpointId;
use iroh_blobs::Hash;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

/// How far back the speed looks: long enough to smooth Wi-Fi's bursts, short enough to show a stall within seconds.
const SPEED_WINDOW: Duration = Duration::from_secs(2);
/// Samples closer together than this say how fast the send buffer filled, not the link: right after a transfer starts
/// or picks up, two of them microseconds apart read as gigabytes a second.
const SPEED_MIN_SPAN: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum Direction {
    Incoming,
    Outgoing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum State {
    /// The sender is hashing the file, before it can offer it.
    Preparing,
    /// Offered, and waiting for the receiving phone's user to accept or decline.
    Offered,
    /// Bytes are moving.
    Transferring,
    /// The link dropped, and the receiver is dialing again. What reached the disk stays.
    Paused,
    /// The whole file arrived and matched its hash.
    Done,
    Declined,
    Cancelled,
    /// The other phone couldn't be reached with the offer or sent data that didn't match the hash, or this phone
    /// couldn't write what arrived.
    Failed,
}

impl State {
    /// Whether the transfer is over, one way or another, and holds nothing in the store.
    pub(crate) fn is_finished(self) -> bool {
        match self {
            Self::Done | Self::Declined | Self::Cancelled | Self::Failed => true,
            Self::Preparing | Self::Offered | Self::Transferring | Self::Paused => false,
        }
    }
}

/// What the sender says about the file, and the receiver shows before accepting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileInfo {
    /// The file's name, as the sender had it.
    pub(crate) name: String,
    /// Bytes.
    pub(crate) size: u64,
    pub(crate) mime_type: String,
    /// The sending phone's name.
    pub(crate) sender: String,
}

pub(crate) struct Transfer {
    pub(crate) id: String,
    pub(crate) direction: Direction,
    pub(crate) peer: EndpointId,
    /// The other phone's name: the sender's own, or the receiver's, as discovery found it.
    pub(crate) peer_name: String,
    pub(crate) file: FileInfo,
    /// Known once the sender has hashed the file.
    pub(crate) hash: Option<Hash>,
    pub(crate) state: State,
    /// Bytes hashed while preparing, then bytes the receiver has: what's on its disk, or how far the sender has sent.
    pub(crate) bytes: u64,
    samples: VecDeque<(Instant, u64)>,
    /// The sender's file, which the node owns and deletes once the transfer ends. The receiver's, once it's whole.
    pub(crate) path: Option<PathBuf>,
    /// An incoming offer's answer, which the stream the offer came on waits for.
    pub(crate) answer: Option<oneshot::Sender<bool>>,
    /// The task that sends the offer or receives the file, stopped when the transfer is cancelled.
    pub(crate) task: Option<AbortHandle>,
    /// When the offer was accepted, which a transfer is given up a day after, if it hasn't ended.
    pub(crate) accepted_at: Option<SystemTime>,
    /// Since when bytes have been moving, while they are.
    moving_since: Option<Instant>,
    /// When bytes last moved, where the moving time stops at a drop: a link that dies is noticed only seconds later.
    last_moved_at: Option<Instant>,
    /// How many fetches of the file are being served, on the sender. More than one means links died unnoticed.
    pub(crate) fetches: u32,
    /// How long bytes moved before `moving_since`, pauses left out, since the node opened.
    moving_time: Duration,
    /// Bytes that crossed the link since the node opened, not counting what was on the disk already.
    moved: u64,
    /// How many times the link dropped, or the app closed, while bytes were moving.
    drops: u32,
}

impl Transfer {
    pub(crate) fn new(
        id: String,
        direction: Direction,
        (peer, peer_name): (EndpointId, String),
        file: FileInfo,
        hash: Option<Hash>,
    ) -> Self {
        Self {
            id,
            direction,
            peer,
            peer_name,
            file,
            hash,
            state: State::Preparing,
            bytes: 0,
            samples: VecDeque::new(),
            path: None,
            answer: None,
            task: None,
            accepted_at: None,
            moving_since: None,
            last_moved_at: None,
            fetches: 0,
            moving_time: Duration::ZERO,
            moved: 0,
            drops: 0,
        }
    }

    /// The offer was accepted, and bytes start moving.
    pub(crate) fn start(&mut self) {
        self.accepted_at = Some(SystemTime::now());
        self.resume();
    }

    /// Bytes move again, from wherever `bytes` says.
    pub(crate) fn resume(&mut self) {
        self.state = State::Transferring;
        self.moving_since = Some(Instant::now());
        self.samples.clear();
    }

    /// The link dropped, or the app closed: what moved stays, and the time until bytes move again isn't counted.
    pub(crate) fn pause(&mut self) {
        self.stop_moving();
        self.state = State::Paused;
        self.drops += 1;
    }

    pub(crate) fn finish(&mut self, state: State) {
        self.stop_moving();
        self.state = state;
        if state == State::Done {
            self.bytes = self.file.size;
        }
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }

    fn stop_moving(&mut self) {
        if let Some(since) = self.moving_since.take() {
            let until = self.last_moved_at.filter(|moved| *moved > since).unwrap_or(since);
            self.moving_time += until - since;
        }
    }

    /// Sets how far the transfer is without counting the bytes as moved: what the receiver found on its disk.
    pub(crate) fn rebase(&mut self, bytes: u64) {
        self.bytes = bytes;
        self.samples.clear();
    }

    /// Records how many bytes are done, for the speed too.
    pub(crate) fn progress(&mut self, bytes: u64) {
        if self.state == State::Transferring && bytes > self.bytes {
            self.moved += bytes - self.bytes;
            self.last_moved_at = Some(Instant::now());
        }
        self.bytes = bytes;
        let now = Instant::now();
        self.samples.push_back((now, bytes));
        while self
            .samples
            .front()
            .is_some_and(|(time, _)| now.duration_since(*time) > SPEED_WINDOW)
        {
            self.samples.pop_front();
        }
    }

    /// Bytes a second over the last two seconds, or 0 when nothing moved in them or they span too little to tell.
    fn bytes_per_second(&self) -> u64 {
        if self.state != State::Transferring {
            return 0;
        }
        let (Some((first_time, first_bytes)), Some((last_time, last_bytes))) =
            (self.samples.front(), self.samples.back())
        else {
            return 0;
        };
        let elapsed = last_time.duration_since(*first_time);
        if elapsed < SPEED_MIN_SPAN || Instant::now().duration_since(*last_time) > SPEED_WINDOW {
            return 0;
        }
        let elapsed = elapsed.as_secs_f64();
        // Truncating to whole bytes a second loses nothing anyone would see.
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let speed = (last_bytes.saturating_sub(*first_bytes) as f64 / elapsed) as u64;
        speed
    }

    pub(crate) fn snapshot(&self) -> Snapshot<'_> {
        Snapshot {
            id: &self.id,
            direction: self.direction,
            peer: self.peer.to_string(),
            peer_name: &self.peer_name,
            file: &self.file,
            state: self.state,
            bytes: self.bytes,
            bytes_per_second: self.bytes_per_second(),
            // The sender's path is its own copy of the file, of no use to the UI.
            path: self
                .path
                .as_ref()
                .filter(|_| self.direction == Direction::Incoming)
                .map(|path| path.to_string_lossy().into_owned()),
            moving_milliseconds: u64::try_from(self.moving_time().as_millis()).unwrap_or(u64::MAX),
            moved_bytes: self.moved,
            drops: self.drops,
        }
    }

    fn moving_time(&self) -> Duration {
        self.moving_time + self.moving_since.map_or(Duration::ZERO, |since| since.elapsed())
    }
}

/// A transfer as the UI sees it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Snapshot<'a> {
    id: &'a str,
    direction: Direction,
    peer: String,
    peer_name: &'a str,
    #[serde(flatten)]
    file: &'a FileInfo,
    state: State,
    bytes: u64,
    bytes_per_second: u64,
    path: Option<String>,
    /// How long bytes moved, pauses left out, since the node opened.
    moving_milliseconds: u64,
    /// Bytes that crossed the link since the node opened: with `moving_milliseconds`, the average speed.
    moved_bytes: u64,
    drops: u32,
}
