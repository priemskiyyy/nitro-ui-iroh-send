//! What a node writes down about the transfers under way, so that one cut by the app being killed picks up again when
//! it's opened: the receiver fetches what it lacks, and the sender serves the file again.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use iroh::EndpointId;
use iroh_blobs::Hash;
use serde::{Deserialize, Serialize};

use crate::transfer::{Direction, FileInfo};

/// A transfer that was accepted and hasn't ended.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Record {
    pub(crate) id: String,
    pub(crate) direction: Direction,
    pub(crate) peer: EndpointId,
    pub(crate) peer_name: String,
    pub(crate) accepted_at: SystemTime,
    pub(crate) hash: Hash,
    pub(crate) file: FileInfo,
    /// The sender's own copy of the file.
    pub(crate) path: Option<PathBuf>,
}

/// Reads the records, or none if there's no file yet or it doesn't parse: the transfers it held are lost, and their
/// data goes with the next garbage collection.
pub(crate) fn load(path: &Path) -> Vec<Record> {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes the records beside `path` and renames them over, so a crash mid-write leaves the last ones whole.
pub(crate) fn save(path: &Path, records: &[Record]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec(records)?)?;
    fs::rename(&temporary, path)
}
