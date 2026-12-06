// The C ABI of iroh_send_core, the Rust crate at the root of this repository. src/abi.rs documents each function,
// and its doc comments are the contract: keep the two in step.

#ifndef IROH_SEND_CORE_H
#define IROH_SEND_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// The Swift module that imports this header builds with C++ interoperability, which would otherwise expect
// C++-mangled names that Rust doesn't export.
#ifdef __cplusplus
extern "C" {
#endif

/// An iroh endpoint, an iroh-blobs store on disk and the transfers under way, opaque to C.
typedef struct IrohSendNode IrohSendNode;

/// What a listener hears about.
typedef enum IrohSendEvent {
  /// A transfer was offered, moved or ended. Told once, the listener isn't told again until the transfers are pulled,
  /// and progress at most four times a second.
  IROH_SEND_EVENT_TRANSFERS = 0,
  /// The endpoint's addresses changed, so what's advertised should change too.
  IROH_SEND_EVENT_ADDRESSES = 1,
} IrohSendEvent;

/// Called from the node's own threads, never from the one that created it.
typedef void (*IrohSendListener)(void *_Nullable context, IrohSendEvent event);

/// UTF-8 bytes that Rust allocated, not NUL-terminated. Free them with iroh_send_string_free.
typedef struct IrohSendString {
  uint8_t *_Nullable data;
  size_t length;
} IrohSendString;

#ifdef __ANDROID__
/// Hands Rust the JVM and the app's context, which iroh needs on Android to read the network's interfaces and DNS
/// servers. Call it once in the process's life, before the first iroh_send_node_create, with a JNI global reference to
/// an android.content.Context that's never deleted.
void iroh_send_android_initialize(void *_Nonnull vm, void *_Nonnull context);
#endif

/// Creates a node that keeps its key, its store and its transfers in the folder `folder`, listening on the local
/// network, and picks up the transfers a node in the same folder was in the middle of when the app was killed. The
/// listener is called with the context from the node's own threads, and must not destroy the node. Returns NULL if
/// the folder isn't an absolute UTF-8 path, can't be written, or the endpoint can't bind a socket.
IrohSendNode *_Nullable iroh_send_node_create(const uint8_t *_Nullable folder, size_t folder_length,
                                              IrohSendListener _Nullable listener, void *_Nullable context);

/// Closes every connection and destroys the node. Transfers under way pick up again when a node opens the same
/// folder. The listener isn't called once this returns.
void iroh_send_node_destroy(IrohSendNode *_Nonnull node);

/// The node's endpoint id: its public key, which other phones dial it by, the same every time the node opens the same
/// folder.
IrohSendString iroh_send_node_id(const IrohSendNode *_Nonnull node);

/// The UDP port the node listens on, over IPv4, which service discovery advertises.
uint16_t iroh_send_node_port(const IrohSendNode *_Nonnull node);

/// The addresses other phones can reach the node at, as ip:port pairs separated by commas, short enough for a DNS-SD
/// TXT record's value. Advertise them again whenever the listener hears IROH_SEND_EVENT_ADDRESSES.
IrohSendString iroh_send_node_addresses(const IrohSendNode *_Nonnull node);

/// Tells the node where another phone can be dialed, as service discovery found it. Hearing of the same phone again
/// replaces its addresses, and a transfer waiting for it dials the new ones at once. Returns false, changing nothing,
/// if the id or an address doesn't parse, or there are no addresses or more than 16.
bool iroh_send_node_add_peer(const IrohSendNode *_Nonnull node, const uint8_t *_Nullable id, size_t id_length,
                             const uint8_t *_Nullable addresses, size_t addresses_length);

/// Tells the node the network may have changed, as when the app comes back to the foreground or the phone joins
/// another Wi-Fi, so that it checks its sockets and addresses now rather than on its own schedule.
void iroh_send_node_network_changed(const IrohSendNode *_Nonnull node);

/// Offers the file at path to the phone peer, named peer_name, under the file's name, as mime_type, from the phone
/// named sender. The file is hashed where it is first, then offered; the other phone fetches it once its user accepts.
/// The node takes the file over: leave it unchanged, and the node deletes it once the transfer ends. Returns the
/// transfer's id, or an empty string, changing nothing, if a string isn't UTF-8, the path isn't absolute or the id
/// doesn't parse.
IrohSendString iroh_send_node_send(const IrohSendNode *_Nonnull node, const uint8_t *_Nullable peer,
                                   size_t peer_length, const uint8_t *_Nullable peer_name, size_t peer_name_length,
                                   const uint8_t *_Nullable path, size_t path_length,
                                   const uint8_t *_Nullable mime_type, size_t mime_type_length,
                                   const uint8_t *_Nullable sender, size_t sender_length);

/// Accepts the offer id: tells the sender, and starts fetching the file into the store, then moves it to a folder of
/// the node's, under the name the sender gave it. Returns false if id isn't an offer waiting for an answer.
bool iroh_send_node_accept(const IrohSendNode *_Nonnull node, const uint8_t *_Nullable id, size_t id_length);

/// Declines the offer id. Returns false if id isn't an offer waiting for an answer.
bool iroh_send_node_decline(const IrohSendNode *_Nonnull node, const uint8_t *_Nullable id, size_t id_length);

/// Stops the transfer id, tells the other phone, and lets go of what it holds in the store. Returns false if there's
/// no such transfer, or it's over.
bool iroh_send_node_cancel(const IrohSendNode *_Nonnull node, const uint8_t *_Nullable id, size_t id_length);

/// Takes the transfer id, which is over, off the list, and deletes the file it received if it's still where the node
/// put it. Returns false if there's no such transfer, or it isn't over.
bool iroh_send_node_forget(const IrohSendNode *_Nonnull node, const uint8_t *_Nullable id, size_t id_length);

/// Every transfer, the newest first, as a JSON array of {"id", "direction", "peer", "peerName", "name", "size",
/// "mimeType", "sender", "state", "bytes", "bytesPerSecond", "path", "movingMilliseconds", "movedBytes", "drops"}.
/// movingMilliseconds and movedBytes count only while bytes move, since the node opened, so a pause doesn't slow the
/// average, and what was on the disk already doesn't speed it up. The listener isn't told of another change until
/// this is called.
IrohSendString iroh_send_node_transfers(const IrohSendNode *_Nonnull node);

/// Frees a string a node returned.
void iroh_send_string_free(IrohSendString string);

#ifdef __cplusplus
}
#endif

#endif
