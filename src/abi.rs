//! The C functions Swift and Kotlin call.
//!
//! A node is created once and lives as long as the app shows it. Strings cross as UTF-8 bytes with a length, not
//! NUL-terminated. Transfers cross as JSON, which the UI pulls when the listener says they changed.

use std::ffi::c_void;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::ptr;
use std::slice;
use std::str::FromStr;

use iroh::{EndpointAddr, EndpointId};

pub use crate::node::{IrohSendEvent, IrohSendListener};
use crate::node::{Listener, Node};

/// The most addresses a phone may be given at once. An advertisement holds a handful.
const MAX_PEER_ADDRESSES: usize = 16;

/// The endpoint, the store and the transfers. C sees it only through a pointer.
pub struct IrohSendNode(Node);

/// UTF-8 bytes that Rust allocated, to be freed with `iroh_send_string_free`.
#[repr(C)]
pub struct IrohSendString {
    /// The first byte, or null when the length is 0.
    pub data: *mut u8,
    /// How many bytes there are.
    pub length: usize,
}

impl IrohSendString {
    fn new(text: String) -> Self {
        if text.is_empty() {
            return Self {
                data: ptr::null_mut(),
                length: 0,
            };
        }
        let bytes = Box::into_raw(text.into_bytes().into_boxed_slice());
        Self {
            data: bytes.cast(),
            length: bytes.len(),
        }
    }
}

/// Hands Rust the JVM and the app's context, which iroh needs on Android to read the network's interfaces and DNS
/// servers. Call it before the first `iroh_send_node_create`.
///
/// # Safety
///
/// Call it once in the process's life. `vm` must be the process's `JavaVM`, and `context` a JNI global reference to an
/// `android.content.Context` that's never deleted.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_android_initialize(vm: *mut c_void, context: *mut c_void) {
    // SAFETY: the caller promises this is the only call, with a JVM and a context that outlive the process's nodes.
    unsafe { ndk_context::initialize_android_context(vm, context) };
}

/// Creates a node that keeps its key, its store and its transfers in the folder `folder`, listening on the local
/// network, and picks up the transfers a node in the same folder was in the middle of when the app was killed.
/// `listener` is called with `context` from the node's own threads whenever the transfers change or the endpoint's
/// addresses do. Returns null if the folder isn't an absolute UTF-8 path, can't be written, or the endpoint can't
/// bind a socket.
///
/// # Safety
///
/// `folder` must point to `folder_length` bytes. `listener`, if given, must be safe to call with `context` from any
/// thread, from several at once, until `iroh_send_node_destroy` returns, and must not call `iroh_send_node_destroy`
/// itself. Destroy the node with `iroh_send_node_destroy`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_create(
    folder: *const u8,
    folder_length: usize,
    listener: Option<IrohSendListener>,
    context: *mut c_void,
) -> *mut IrohSendNode {
    // SAFETY: the caller promises `folder` points to `folder_length` bytes.
    let Some(folder) = (unsafe { str_or_none(folder, folder_length) }) else {
        return ptr::null_mut();
    };
    let folder = Path::new(folder);
    if !folder.is_absolute() {
        return ptr::null_mut();
    }
    // SAFETY: the caller promises the listener may be called with the context from any thread until the node is
    // destroyed.
    let listener = unsafe { Listener::new(listener.unwrap_or(ignore), context) };
    match Node::new(folder, listener) {
        Ok(node) => Box::into_raw(Box::new(IrohSendNode(node))),
        Err(_) => ptr::null_mut(),
    }
}

/// Closes every connection and destroys the node. Transfers under way pick up again when a node opens the same
/// folder. The listener isn't called once this returns.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`, not be in use on another thread, and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_destroy(node: *mut IrohSendNode) {
    // SAFETY: the caller promises the node came from `iroh_send_node_create` and gives up its pointer.
    let IrohSendNode(node) = *unsafe { Box::from_raw(node) };
    node.close();
}

/// The node's endpoint id: its public key, which other phones dial it by. It's the same every time the node opens the
/// same folder.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`. Free the string with `iroh_send_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_id(node: *const IrohSendNode) -> IrohSendString {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    IrohSendString::new(node.id().to_string())
}

/// The UDP port the node listens on, over IPv4, which service discovery advertises.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_port(node: *const IrohSendNode) -> u16 {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    node.port()
}

/// The addresses other phones can reach the node at, as `ip:port` pairs separated by commas, short enough for a
/// DNS-SD TXT record's value. Advertise them again whenever the listener hears `IROH_SEND_EVENT_ADDRESSES`.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`. Free the string with `iroh_send_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_addresses(node: *const IrohSendNode) -> IrohSendString {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    IrohSendString::new(node.advertised_addresses())
}

/// Tells the node where another phone can be dialed: what that phone's `iroh_send_node_id` and
/// `iroh_send_node_addresses` gave, as service discovery carried them. Hearing of the same phone again replaces its
/// addresses, and a transfer waiting for it dials the new ones at once. Returns false, changing nothing, if the id or
/// an address doesn't parse, or there are no addresses or more than 16. The node's own id is accepted and ignored.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`. `id` must point to `id_length` bytes and `addresses` to
/// `addresses_length`, unless the length is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_add_peer(
    node: *const IrohSendNode,
    id: *const u8,
    id_length: usize,
    addresses: *const u8,
    addresses_length: usize,
) -> bool {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    // SAFETY: the caller promises `id` points to `id_length` bytes.
    let id = unsafe { str_or_empty(id, id_length) };
    // SAFETY: the caller promises `addresses` points to `addresses_length` bytes.
    let addresses = unsafe { str_or_empty(addresses, addresses_length) };
    let Some(address) = parse_peer(id, addresses) else {
        return false;
    };
    node.add_peer(address);
    true
}

/// Tells the node the network may have changed, as when the app comes back to the foreground or the phone joins
/// another Wi-Fi, so that it checks its sockets and addresses now rather than on its own schedule.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_network_changed(node: *const IrohSendNode) {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    node.network_changed();
}

/// Offers the file at `path` to the phone `peer`, named `peer_name`, under the file's name, as `mime_type`, from the
/// phone named `sender`. The file is hashed where it is first, then offered; the other phone fetches it once its user accepts.
/// The node takes the file over: leave it unchanged, and the node deletes it once the transfer ends. Returns the
/// transfer's id, or an empty string, changing nothing, if a string isn't UTF-8, the path isn't absolute or the id
/// doesn't parse.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`, and each pointer must point to as many bytes as its length says,
/// unless that's 0. Free the string with `iroh_send_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_send(
    node: *const IrohSendNode,
    peer: *const u8,
    peer_length: usize,
    peer_name: *const u8,
    peer_name_length: usize,
    path: *const u8,
    path_length: usize,
    mime_type: *const u8,
    mime_type_length: usize,
    sender: *const u8,
    sender_length: usize,
) -> IrohSendString {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    // SAFETY: the caller promises each pointer points to its length in bytes.
    let (Some(peer), Some(peer_name), Some(path), Some(mime_type), Some(sender)) = (
        unsafe { str_or_none(peer, peer_length) },
        // SAFETY: as above.
        unsafe { str_or_none(peer_name, peer_name_length) },
        // SAFETY: as above.
        unsafe { str_or_none(path, path_length) },
        // SAFETY: as above.
        unsafe { str_or_none(mime_type, mime_type_length) },
        // SAFETY: as above.
        unsafe { str_or_none(sender, sender_length) },
    ) else {
        return IrohSendString::new(String::new());
    };
    let (Ok(peer), path) = (EndpointId::from_str(peer), PathBuf::from(path)) else {
        return IrohSendString::new(String::new());
    };
    if !path.is_absolute() {
        return IrohSendString::new(String::new());
    }
    IrohSendString::new(node.send(
        (peer, peer_name.to_owned()),
        path,
        mime_type.to_owned(),
        sender.to_owned(),
    ))
}

/// Accepts the offer `id`: tells the sender, and starts fetching the file into the store, then moves it to a folder
/// of the node's, under the name the sender gave it. Returns false if `id` isn't an offer waiting for an answer.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`, and `id` must point to `id_length` bytes, unless that's 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_accept(node: *const IrohSendNode, id: *const u8, id_length: usize) -> bool {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    // SAFETY: the caller promises `id` points to `id_length` bytes.
    node.accept(unsafe { str_or_empty(id, id_length) })
}

/// Declines the offer `id`. Returns false if `id` isn't an offer waiting for an answer.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`, and `id` must point to `id_length` bytes, unless that's 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_decline(node: *const IrohSendNode, id: *const u8, id_length: usize) -> bool {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    // SAFETY: the caller promises `id` points to `id_length` bytes.
    node.decline(unsafe { str_or_empty(id, id_length) })
}

/// Stops the transfer `id`, tells the other phone, and lets go of what it holds in the store. Returns false if there's
/// no such transfer, or it's over.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`, and `id` must point to `id_length` bytes, unless that's 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_cancel(node: *const IrohSendNode, id: *const u8, id_length: usize) -> bool {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    // SAFETY: the caller promises `id` points to `id_length` bytes.
    node.cancel(unsafe { str_or_empty(id, id_length) })
}

/// Takes the transfer `id`, which is over, off the list, and deletes the file it received if it's still where the
/// node put it. Returns false if there's no such transfer, or it isn't over.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`, and `id` must point to `id_length` bytes, unless that's 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_forget(node: *const IrohSendNode, id: *const u8, id_length: usize) -> bool {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    // SAFETY: the caller promises `id` points to `id_length` bytes.
    node.forget(unsafe { str_or_empty(id, id_length) })
}

/// Every transfer, the newest first, as a JSON array. Each is `{"id", "direction", "peer", "name", "size",
/// "mimeType", "sender", "state", "bytes", "bytesPerSecond", "path", "milliseconds"}`: `direction` is `INCOMING` or
/// `OUTGOING`; `state` is `PREPARING`, `OFFERED`, `TRANSFERRING`, `PAUSED`, `DONE`, `DECLINED`, `CANCELLED` or
/// `FAILED`; `bytes` counts what's hashed while preparing, then what the receiver has; `path` is where a received file
/// was saved, once it's done; `milliseconds` is how long it took, from acceptance to the last byte. The listener isn't
/// told of another change until this is called.
///
/// # Safety
///
/// `node` must come from `iroh_send_node_create`. Free the string with `iroh_send_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_node_transfers(node: *const IrohSendNode) -> IrohSendString {
    // SAFETY: the caller promises a live node.
    let IrohSendNode(node) = unsafe { &*node };
    IrohSendString::new(node.transfers_json())
}

/// Frees a string a node returned.
///
/// # Safety
///
/// `string` must come from one of these functions, and not be freed twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iroh_send_string_free(string: IrohSendString) {
    if string.data.is_null() {
        return;
    }
    // SAFETY: the caller promises the bytes came from `IrohSendString::new`, which leaked a boxed slice of this
    // length.
    drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(string.data, string.length)) });
}

fn parse_peer(id: &str, addresses: &str) -> Option<EndpointAddr> {
    let id = EndpointId::from_str(id).ok()?;
    let addresses = addresses
        .split(',')
        .map(SocketAddr::from_str)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if addresses.is_empty() || addresses.len() > MAX_PEER_ADDRESSES {
        return None;
    }
    Some(
        addresses
            .into_iter()
            .fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr),
    )
}

unsafe extern "C" fn ignore(_context: *mut c_void, _event: IrohSendEvent) {}

/// # Safety
///
/// `bytes` must point to `length` bytes, unless `length` is 0.
unsafe fn str_or_none<'a>(bytes: *const u8, length: usize) -> Option<&'a str> {
    if length == 0 {
        return Some("");
    }
    // SAFETY: the caller promises `bytes` points to `length` bytes.
    std::str::from_utf8(unsafe { slice::from_raw_parts(bytes, length) }).ok()
}

/// Like `str_or_none`, with bytes that aren't UTF-8 read as nothing, which then matches no transfer.
///
/// # Safety
///
/// `bytes` must point to `length` bytes, unless `length` is 0.
unsafe fn str_or_empty<'a>(bytes: *const u8, length: usize) -> &'a str {
    // SAFETY: the caller promises `bytes` points to `length` bytes.
    unsafe { str_or_none(bytes, length) }.unwrap_or_default()
}
