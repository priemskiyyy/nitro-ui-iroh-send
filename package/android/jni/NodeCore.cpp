// The JNI side of NodeCore.kt: each function passes its arguments straight to iroh_send_core. Strings cross as UTF-8
// in byte arrays, both ways, since JNI's own string functions speak a modified UTF-8 that garbles emoji.
//
// A node's handle owns the Rust node and the Kotlin listener Rust calls from its own threads, which attach to the JVM
// on their first event and detach when they end.

#include <jni.h>
#include <sys/syscall.h>
#include <unistd.h>

#include <cstdint>
#include <mutex>
#include <vector>

#include "iroh_send_core.h"

// iroh-blobs flushes the store's filesystem with syncfs when it opens, which bionic only wraps from Android 9 (API 28),
// while NitroUI targets Android 8 (API 26). The kernel has had the system call since Linux 2.6.39, so this calls it
// directly. Hidden, so it stays this library's own and never stands in for bionic's elsewhere.
extern "C" __attribute__((visibility("hidden"))) int syncfs(int descriptor) {
  return static_cast<int>(syscall(__NR_syncfs, descriptor));
}

namespace {

struct Listener {
  JavaVM *vm;
  jobject object;
  jmethodID hear;
};

struct Handle {
  IrohSendNode *node;
  Listener *listener;
};

// Rust's threads live as long as the node, so each attaches once rather than around every event, and this detaches
// it when it ends, as the JVM asks of every thread it was attached to.
struct ThreadAttachment {
  JavaVM *vm = nullptr;

  ~ThreadAttachment() {
    if (vm != nullptr) {
      vm->DetachCurrentThread();
    }
  }
};

thread_local ThreadAttachment attachment;

// Rust takes the JVM and a context once in the process's life, however many nodes it opens.
std::once_flag androidInitialization;

JNIEnv *attachedEnvironment(JavaVM *vm) {
  JNIEnv *env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void **>(&env), JNI_VERSION_1_6) == JNI_OK) {
    return env;
  }
  // As a daemon, the thread doesn't keep the process from exiting.
  if (vm->AttachCurrentThreadAsDaemon(&env, nullptr) != JNI_OK) {
    return nullptr;
  }
  attachment.vm = vm;
  return env;
}

void deliver(void *context, IrohSendEvent event) {
  auto *listener = static_cast<Listener *>(context);
  JNIEnv *env = attachedEnvironment(listener->vm);
  if (env == nullptr) {
    return;
  }
  env->CallVoidMethod(listener->object, listener->hear, static_cast<jint>(event));
  // An exception can't travel up through Rust, so it ends here, in the log.
  if (env->ExceptionCheck()) {
    env->ExceptionDescribe();
    env->ExceptionClear();
  }
}

IrohSendNode *nodeOf(jlong handle) {
  return reinterpret_cast<Handle *>(handle)->node;
}

std::vector<uint8_t> bytesOf(JNIEnv *env, jbyteArray array) {
  const jsize length = env->GetArrayLength(array);
  std::vector<uint8_t> bytes(static_cast<size_t>(length));
  env->GetByteArrayRegion(array, 0, length, reinterpret_cast<jbyte *>(bytes.data()));
  return bytes;
}

jbyteArray arrayOf(JNIEnv *env, IrohSendString string) {
  const auto length = static_cast<jsize>(string.length);
  jbyteArray array = env->NewByteArray(length);
  if (array != nullptr && length > 0) {
    env->SetByteArrayRegion(array, 0, length, reinterpret_cast<const jbyte *>(string.data));
  }
  iroh_send_string_free(string);
  return array;
}

// One of the C functions that take a transfer's id.
using IdFunction = bool (*)(const IrohSendNode *, const uint8_t *, size_t);

jboolean callWithId(JNIEnv *env, jlong handle, jbyteArray id, IdFunction function) {
  const std::vector<uint8_t> idBytes = bytesOf(env, id);
  return function(nodeOf(handle), idBytes.data(), idBytes.size());
}

} // namespace

extern "C" {

JNIEXPORT jlong JNICALL Java_com_margelo_nitro_irohsend_NodeCore_create(JNIEnv *env, jclass, jbyteArray folder,
                                                                        jobject listener, jobject appContext) {
  JavaVM *vm = nullptr;
  if (env->GetJavaVM(&vm) != JNI_OK) {
    return 0;
  }
  std::call_once(androidInitialization, [env, vm, appContext] {
    iroh_send_android_initialize(vm, env->NewGlobalRef(appContext));
  });
  jclass type = env->GetObjectClass(listener);
  jmethodID hear = env->GetMethodID(type, "hear", "(I)V");
  env->DeleteLocalRef(type);
  if (hear == nullptr) {
    return 0;
  }
  auto *context = new Listener{vm, env->NewGlobalRef(listener), hear};
  const std::vector<uint8_t> folderBytes = bytesOf(env, folder);
  IrohSendNode *node = iroh_send_node_create(folderBytes.data(), folderBytes.size(), deliver, context);
  if (node == nullptr) {
    env->DeleteGlobalRef(context->object);
    delete context;
    return 0;
  }
  return reinterpret_cast<jlong>(new Handle{node, context});
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_irohsend_NodeCore_destroy(JNIEnv *env, jclass, jlong handle) {
  auto *owned = reinterpret_cast<Handle *>(handle);
  // Rust calls the listener no more once this returns, so it can go too.
  iroh_send_node_destroy(owned->node);
  env->DeleteGlobalRef(owned->listener->object);
  delete owned->listener;
  delete owned;
}

JNIEXPORT jbyteArray JNICALL Java_com_margelo_nitro_irohsend_NodeCore_id(JNIEnv *env, jclass, jlong handle) {
  return arrayOf(env, iroh_send_node_id(nodeOf(handle)));
}

JNIEXPORT jint JNICALL Java_com_margelo_nitro_irohsend_NodeCore_port(JNIEnv *, jclass, jlong handle) {
  return iroh_send_node_port(nodeOf(handle));
}

JNIEXPORT jbyteArray JNICALL Java_com_margelo_nitro_irohsend_NodeCore_addresses(JNIEnv *env, jclass, jlong handle) {
  return arrayOf(env, iroh_send_node_addresses(nodeOf(handle)));
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_irohsend_NodeCore_addPeer(JNIEnv *env, jclass, jlong handle,
                                                                           jbyteArray id, jbyteArray addresses) {
  const std::vector<uint8_t> idBytes = bytesOf(env, id);
  const std::vector<uint8_t> addressBytes = bytesOf(env, addresses);
  return iroh_send_node_add_peer(nodeOf(handle), idBytes.data(), idBytes.size(), addressBytes.data(),
                                 addressBytes.size());
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_irohsend_NodeCore_networkChanged(JNIEnv *, jclass, jlong handle) {
  iroh_send_node_network_changed(nodeOf(handle));
}

JNIEXPORT jbyteArray JNICALL Java_com_margelo_nitro_irohsend_NodeCore_send(JNIEnv *env, jclass, jlong handle,
                                                                          jbyteArray peer, jbyteArray peerName,
                                                                          jbyteArray path, jbyteArray mimeType,
                                                                          jbyteArray sender) {
  const std::vector<uint8_t> peerBytes = bytesOf(env, peer);
  const std::vector<uint8_t> peerNameBytes = bytesOf(env, peerName);
  const std::vector<uint8_t> pathBytes = bytesOf(env, path);
  const std::vector<uint8_t> mimeTypeBytes = bytesOf(env, mimeType);
  const std::vector<uint8_t> senderBytes = bytesOf(env, sender);
  return arrayOf(env, iroh_send_node_send(nodeOf(handle), peerBytes.data(), peerBytes.size(), peerNameBytes.data(),
                                          peerNameBytes.size(), pathBytes.data(), pathBytes.size(),
                                          mimeTypeBytes.data(), mimeTypeBytes.size(), senderBytes.data(),
                                          senderBytes.size()));
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_irohsend_NodeCore_accept(JNIEnv *env, jclass, jlong handle,
                                                                          jbyteArray id) {
  return callWithId(env, handle, id, iroh_send_node_accept);
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_irohsend_NodeCore_decline(JNIEnv *env, jclass, jlong handle,
                                                                           jbyteArray id) {
  return callWithId(env, handle, id, iroh_send_node_decline);
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_irohsend_NodeCore_cancel(JNIEnv *env, jclass, jlong handle,
                                                                          jbyteArray id) {
  return callWithId(env, handle, id, iroh_send_node_cancel);
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_irohsend_NodeCore_forget(JNIEnv *env, jclass, jlong handle,
                                                                          jbyteArray id) {
  return callWithId(env, handle, id, iroh_send_node_forget);
}

JNIEXPORT jbyteArray JNICALL Java_com_margelo_nitro_irohsend_NodeCore_transfers(JNIEnv *env, jclass, jlong handle) {
  return arrayOf(env, iroh_send_node_transfers(nodeOf(handle)));
}

} // extern "C"
