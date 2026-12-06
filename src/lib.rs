//! Files sent between phones on the same network, peer to peer, with no server and no account.
//!
//! A [`IrohSendNode`] holds an iroh endpoint and an iroh-blobs store on disk. Sending a file offers it to another
//! phone, which shows who's sending what and how big, and fetches it once the user accepts. iroh-blobs identifies the
//! file by its BLAKE3 hash and checks every 16 KiB of it as it streams, so a transfer cut halfway picks up from what
//! reached the disk, and data that doesn't match the hash is never saved. Swift and Kotlin drive it through the C
//! functions in [`abi`], and pass on the phones the platform's own service discovery finds.

mod abi;
mod node;
mod offer;
mod provider;
mod receive;
mod records;
mod send;
mod transfer;

pub use abi::*;
