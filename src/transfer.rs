//! A transfer, as both phones track it, and the JSON the UI pulls to show it.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use iroh::EndpointId;
use iroh_blobs::Hash;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

/// How far back the speed looks: long enough to smooth Wi-Fi's bursts, short enough to show a stall within seconds.
const SPEED_WINDOW: Duration = Duration::from_secs(2);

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
    /// The other phone couldn't be reached with the offer, or sent data that didn't match the hash.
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
    /// When the file started moving, from the offer's acceptance.
    started: Option<Instant>,
    /// How long the file took, from acceptance to the last byte, pauses included.
    pub(crate) duration: Option<Duration>,
}

impl Transfer {
    pub(crate) fn new(id: String, direction: Direction, peer: EndpointId, file: FileInfo, hash: Option<Hash>) -> Self {
        Self {
            id,
            direction,
            peer,
            file,
            hash,
            state: State::Preparing,
            bytes: 0,
            samples: VecDeque::new(),
            path: None,
            answer: None,
            task: None,
            started: None,
            duration: None,
        }
    }

    pub(crate) fn start(&mut self) {
        self.state = State::Transferring;
        self.started = Some(Instant::now());
        self.samples.clear();
    }

    pub(crate) fn finish(&mut self, state: State) {
        self.state = state;
        if state == State::Done {
            self.bytes = self.file.size;
            self.duration = self.started.map(|started| started.elapsed());
        }
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }

    /// Records how many bytes are done, for the speed too.
    pub(crate) fn progress(&mut self, bytes: u64) {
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

    /// Bytes a second over the last two seconds, or 0 when nothing moved in them.
    fn bytes_per_second(&self) -> u64 {
        if self.state != State::Transferring {
            return 0;
        }
        let (Some((first_time, first_bytes)), Some((last_time, last_bytes))) =
            (self.samples.front(), self.samples.back())
        else {
            return 0;
        };
        let elapsed = last_time.duration_since(*first_time).as_secs_f64();
        if elapsed <= 0.0 || Instant::now().duration_since(*last_time) > SPEED_WINDOW {
            return 0;
        }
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
            milliseconds: self
                .duration
                .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)),
        }
    }
}

/// A transfer as the UI sees it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Snapshot<'a> {
    id: &'a str,
    direction: Direction,
    peer: String,
    #[serde(flatten)]
    file: &'a FileInfo,
    state: State,
    bytes: u64,
    bytes_per_second: u64,
    path: Option<String>,
    milliseconds: Option<u64>,
}
