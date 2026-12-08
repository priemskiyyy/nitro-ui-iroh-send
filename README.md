# nitro-ui-iroh-send

AirDrop between an iPhone and an Android phone, more or less. Open the app on both, tap the other phone, and the video or file goes straight across the Wi-Fi: no server, no account, no cable, no upload. The bytes move with [iroh-blobs](https://github.com/n0-computer/iroh-blobs), which checks every chunk against the file's [BLAKE3](https://github.com/BLAKE3-team/BLAKE3) hash as it lands and, after a dropped link or a killed app, asks only for what's missing. The link is [iroh](https://iroh.computer), Rust peer-to-peer over QUIC; the views are [NitroUI](https://nitro-ui.com)'s, native on iOS and Android.

> [!WARNING]
> An experiment, not meant for apps in production. It's for NitroUI 0.4 on iOS and Android, and NitroUI itself is in alpha. Anyone on the same network sees a phone's name and can offer it files: nothing is received until it's accepted, but the sender's name is whatever the sender says it is.

## What's peer to peer, exactly

- **The bytes** go from one phone to the other over QUIC on the network they share, and nowhere else. iroh runs with its minimal preset: no relays, no address lookup, no port mapping and no metrics. QUIC's TLS 1.3 authenticates each end by its endpoint id, a key each phone makes on first launch.
- **Finding each other** is the system's own DNS-SD on the local network: Bonjour on iOS, network service discovery on Android. No internet, and no server in between.
- **Unlike AirDrop**, the phones need a network in common: the same Wi-Fi, or one phone's hotspot, which needs no internet either. AirDrop makes a radio link of its own (AWDL), which isn't open to other apps. Wi-Fi that keeps devices from seeing each other, as many office networks do, keeps the phones apart too: that's the network, not a bug, and a hotspot gets around it.

## Using it

It isn't on npm, as it's an experiment. To try it in an app, pack it from this repo, which builds the Rust library for iOS and Android first and needs the tools under [Build and test](#build-and-test), then add the tarball:

```sh
git clone https://github.com/priemskiyyy/nitro-ui-iroh-send
cd nitro-ui-iroh-send/package && npm pack
cd <your app> && pnpm add <path to>/nitro-ui-iroh-send/package/nitro-ui-iroh-send-0.1.0.tgz
```

Then run `nitro-ui prepare` (an app made with `create-nitro-ui` runs it on `pnpm install`) and rebuild the app. On iOS, the app's Info.plist lists `_irohsend._udp` among its `NSBonjourServices`, and has an `NSLocalNetworkUsageDescription` and, to save videos and photos, an `NSPhotoLibraryAddUsageDescription`; `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace` show the app's folder in Files, where other files go. On Android it needs the `INTERNET` permission, and nothing for discovery, picking or saving.

```tsx
import { createIrohSend, IrohSend, useObserved } from "nitro-ui-iroh-send";

const node = createIrohSend(); // nothing asks for the network until open
node.open(IrohSend.getDeviceName()); // advertises this phone, finds the others, picks up unfinished transfers

const Nearby = () => {
  const phones = useObserved(node.phones); // [{ id, name }], never this phone
  const transfers = useObserved(node.transfers); // every transfer, the newest first
  // …
};

const video = await node.pick("VIDEO"); // Photos, or Android's photo picker; "FILE" for Files or the file picker
const [phone] = node.phones.get();
if (video !== undefined && phone !== undefined) node.send(phone, video); // the node takes the copy over, deletes it after

node.accept(id); // on the other phone, for a transfer that's OFFERED; or node.decline(id)
node.cancel(id); // either phone, any time before it's over
const destination = await node.save(transfer); // PHOTOS or FILES on iOS; MOVIES, PICTURES or DOWNLOADS on Android
node.forget(id); // off the list, deleting what arrived unless it was saved
node.close(); // stops advertising; a transfer under way picks up on the next open
```

A transfer has an `id`, a `direction`, the other phone's `peerName`, the file's `name`, `size` and `mimeType`, `bytes` so far, `bytesPerSecond`, `movingMilliseconds` and `movedBytes` for the time bytes moved and what this link carried of them, `drops`, the received file's `path`, and a `state`, one of `PREPARING`, `OFFERED`, `TRANSFERRING`, `PAUSED`, `DONE`, `DECLINED`, `CANCELLED` and `FAILED`. While one is under way the screen stays on.

## How it works

- **Offering.** The sender hashes the file where it is, without copying it, and keeps it under a tag in iroh-blobs' file store. It offers the hash, the name, the size and the type on a little protocol of its own (`nitro-ui-iroh-send/offer/1`, length-prefixed JSON), and waits, however long the other phone's user takes. Closing that stream withdraws the offer.
- **Fetching.** Accepting starts the receiver pulling the hash over iroh-blobs' own protocol. Every chunk is checked against the hash as it lands, so a byte the sender changed or a disk corrupted never gets in, and the sender serves only the file it offered, only to the phone it offered it to. The whole file is then moved, not copied, out of the store and into the app's folder, and the receiver tells the sender, which lets its copy go.
- **Dropping and picking up.** Links ping every second and die after five silent seconds. The receiver keeps what arrived under its tag, dials again every second, or as soon as discovery finds the sender somewhere new, and asks only for the rest. Both phones write the transfers under way to disk, so a killed app picks them up on its next launch; a transfer still unfinished a day after it was accepted is given up there, and its data deleted. Cancelling tells the other phone; if it's out of reach, a receiver learns when it asks for the rest and the sender refuses. A receiver that can't write what arrives, as when its disk is full, or that's sent data that doesn't match, ends the transfer and tells the sender, rather than dialing again for ever.
- **Honest numbers.** A transfer's time counts only while bytes move, from the moment they start to the last one, and its speed only the bytes this link carried, not what was already on disk: a sender closed and opened again counts from where the receiver's fetch starts, not from zero. `bytesPerSecond` covers the last two seconds, and is 0 until there's half a second to go on and once nothing has moved for two. Each drop is counted, including a receiver killed and back before the sender noticed: the sender sees a new fetch while the old one still looks alive.
- **Off the main thread.** Hashing, sending, receiving and the disk run on the Rust core's own threads. Picking and saving move a file where they can, which is a rename, and copy it on a queue of their own where they can't: out of Android's pickers and into MediaStore. JavaScript hears that something changed, at most four times a second for progress, and pulls the list as JSON. While a transfer is under way it hears once a second too, so a link gone quiet stops showing a speed before the 5-second idle timeout gives up on it.
- **Finding each other.** Each phone advertises `_irohsend._udp` with a TXT record of its name, its endpoint id and its addresses, so a phone that sees it needs no further lookup. iOS and Android speak the same DNS-SD, so an iPhone and an Android phone find each other. The system's mDNS daemon does the multicast, so the app needs no multicast entitlement on iOS and no multicast lock on Android. A phone that leaves without a word, its Wi-Fi off or out of range, can stay listed until the system's mDNS cache lets it go; an offer to it fails once it can't be dialed.
- **Coming back.** A phone back from the background, or on another Wi-Fi, checks its sockets and addresses, advertises again, and starts browsing anew.

## In the background

Neither phone moves files in the background for long, as this is an app, not a system service:

- **While a transfer is under way, the screen stays on**, on both phones: `isIdleTimerDisabled` on iOS, `FLAG_KEEP_SCREEN_ON` on Android. A phone left alone mid-transfer doesn't lock on its own. Nor does one with an offer still unanswered or a transfer paused for the other phone: it stays on until the transfer ends or someone cancels it.
- **Leaving the app** on iOS asks for the background time iOS gives an app that leaves mid-task, about half a minute; then iOS suspends it. On Android the app goes on until the system freezes it, which is soon on recent versions; there's no foreground service, which would need a notification and a permission of its own.
- **Either way the transfer pauses**, the other phone says it's waiting, and it picks up where it stopped when the app comes back, or on its next launch if it was killed.

## On Android

The same Rust core, built as a static library for each ABI and linked into NitroUI's runtime, under the same TypeScript spec. Kotlin does what Swift does on iOS, and where Android works differently:

- **JNI.** A small C++ bridge passes strings as UTF-8 byte arrays both ways, since JNI's own string functions speak a modified UTF-8 that garbles emoji. Rust's threads attach to the JVM once, on their first event, and detach when they end. iroh-blobs flushes its store with `syncfs`, which bionic only has from Android 9, so the bridge calls the system call itself on Android 8.
- **Picking** is the system photo picker for videos and the file picker for files, through the activity's result registry, so the app needs no storage permission. The photo picker hides a video's file name, so one picked there arrives as `<number>.mp4`.
- **Saving** goes through MediaStore, into `Movies/IrohSend`, `Pictures/IrohSend` or `Download/IrohSend`, which needs Android 10. On Android 8 and 9 saving fails, and the file stays in the app.
- **Discovery** looks services up one at a time, as Android does, and a lookup that fails goes back in line after a second, unless discovery has lost the service meanwhile.

## Numbers

Release builds.

- **Size.** The Rust core built alone as a stripped shared library, which is roughly what an app gains: 4.2 MB on iOS arm64 (2.5 MB compressed) and 5.8 MB on Android arm64 (3.1 MB). The static libraries in the package are bigger, as the linker hasn't dropped what's unused yet.
- **Between two simulators on one Mac**, over loopback: a 200 MB file in about 2 s, 100 to 180 MB/s. That's the code's ceiling, hashing and disk included, not the radio's.
- **On a Galaxy A14 alone**, over loopback with the sender and the receiver on the one phone: 200 MiB in about 4 s, 49 to 56 MB/s, hashed beforehand in 0.75 s. That's the phone's ceiling, some twenty times what its Wi-Fi carried below. Built for speed rather than size, it's 70 to 84 MB/s, for 1 MB more: not worth it while the radio sets the pace.
- **From a Galaxy A14 to an iPhone 17 over home Wi-Fi**: 210 MB in 73 s, 2.9 MB/s. The Galaxy was on the 2.4 GHz band at the edge of the router's range, at −86 dBm and a 13 to 19 Mbit/s link, where plain TCP to a Mac carried 0.2 to 0.8 MB/s.
- **On an iPhone 17 and a Galaxy A14 with a good link**, near the router or on a hotspot, a 2 GB file: **still to measure**, each way, with the time to find each other, the time to pick up after a drop, peak memory and app size.

## The demo

- **Others see you as** the phone's name; tap it to change it.
- **Video** and **File** open the system's pickers, and **200 MB test** writes a file of random bytes to send. Then tap a phone.
- **Transfers** show progress and speed, and **Accept** or **Decline** on the phone offered a file. A file that arrives is saved at once: videos and photos to Photos on iOS and to Movies or Pictures on Android, anything else to the app's folder in Files or to Downloads.
- **Simulators** on one Mac find each other on loopback, since the Mac's firewall can drop LAN traffic to a simulator's app. An Android emulator sees them too, and dials their loopback addresses at 10.0.2.2, so it can send to a simulator. It sits behind a NAT of its own that nothing on the Mac can dial into, so it receives only from a simulator it has just dialed: send from the emulator first.

## What's here

| Path             |                                                                                                                                                                                                                                                    |
| ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/`, `tests/` | The Rust crate: the node and its endpoint (`node.rs`), sending (`send.rs`, `provider.rs`), receiving (`receive.rs`), the offer protocol (`offer.rs`), transfers and their records, and the C functions (`abi.rs`), tested through those functions. |
| `include/`       | The C header and module map that Swift imports as `IrohSendCore`.                                                                                                                                                                                  |
| `package/`       | The Nitro module: its TypeScript (`src/`), the Swift (`ios/`) and the Kotlin and JNI (`android/`) that implement it, and `Package.swift`.                                                                                                          |
| `example/`       | The demo app, with its iOS and Android projects, and the module's tests, which run inside it (`__tests__/`).                                                                                                                                       |
| `scripts/`       | `build-ios.sh` builds the crate into `package/Frameworks/IrohSendCore.xcframework`, `build-android.sh` into `package/android/libs`, and `third-party-notices.mjs` lists the crates they link.                                                      |

## Build and test

Rust from [rustup](https://rustup.rs), Node 24, pnpm 10, [Bun](https://bun.sh) 1.4 (NitroUI's CLI runs on it), and Xcode for iOS, or JDK 17 and the Android SDK with its NDK, as Android Studio installs them, for Android.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
cargo test                     # sending, dropping, picking up and refusing, through the C functions
cargo clippy --all-targets -- -D warnings
scripts/build-ios.sh           # the xcframework the module links; SLICES=simulator for the simulator's alone
pnpm install                   # also generates the module's bindings, with nitro-ui prepare
pnpm typecheck && pnpm lint && pnpm format:check
cd example
pnpm ios --device <UDID> --release   # builds the demo and opens it on that simulator
pnpm test --device <UDID>            # the module's tests, inside the demo on that simulator
pnpm device <team ID>                # a Release build on the iPhone connected by cable; --no-launch to only install it
```

And for Android:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
scripts/build-android.sh       # the static libraries the module links; ABIS=arm64-v8a for phones and Apple silicon emulators
cd example
pnpm android --device <serial> --release   # builds the demo and opens it on that phone or emulator
pnpm test:android --device <serial>        # the module's tests, inside the demo
```

The in-app tests open two nodes in folders of their own, which find each other through discovery as two phones would. After changing Cargo.lock, `node scripts/third-party-notices.mjs` writes the package's notices again.

## License

MIT. iroh and iroh-blobs are MIT or Apache-2.0, and NitroUI MIT. The prebuilt libraries link the crates in `package/THIRD-PARTY-NOTICES.md`.
