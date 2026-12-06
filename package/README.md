# nitro-ui-iroh-send

Phones nearby send each other videos and files directly, with no server and no account: found through the system's own DNS-SD, linked over [iroh](https://iroh.computer), and moved with [iroh-blobs](https://github.com/n0-computer/iroh-blobs), which checks every chunk against the file's BLAKE3 hash as it lands and picks up after a drop, for [NitroUI](https://nitro-ui.com) apps on iOS and Android. An iPhone and an Android phone send to each other as two of a kind do.

> [!WARNING]
> An experiment, not meant for apps in production. It's for NitroUI 0.3 on iOS and Android, and NitroUI itself is in alpha. Anyone on the same network sees a phone's name and can offer it files, which arrive only once accepted.

## Using it

It isn't on npm, as it's an experiment. Pack it from [the repo](https://github.com/priemskiyyy/nitro-ui-iroh-send) with `npm pack` in `package/`, which builds the Rust library for iOS and Android first, then add the tarball to an app with `pnpm add <path to the tarball>`.

Then run `nitro-ui prepare` (an app made with `create-nitro-ui` runs it on `pnpm install`) and rebuild the app. On iOS, list `_irohsend._udp` in the app's `NSBonjourServices`, and add an `NSLocalNetworkUsageDescription` and an `NSPhotoLibraryAddUsageDescription`. The tarball carries the Rust library built for iOS 16 and later, on devices and on simulators on Apple silicon and Intel Macs, and for Android 8 and later, on arm64 phones and emulators and on x86_64 emulators, so the app itself needs no Rust. Saving on Android needs Android 10.

```tsx
import { createIrohSend, IrohSend, useObserved } from "nitro-ui-iroh-send";

const node = createIrohSend();
node.open(IrohSend.getDeviceName()); // finds phones nearby, and picks up transfers left unfinished

const phones = useObserved(node.phones); // in a component: [{ id, name }]
const video = await node.pick("VIDEO"); // or "FILE"
if (video !== undefined) node.send(phones[0], video);

node.accept(id); // on the other phone; then node.save(transfer) puts it in Photos, Files, Movies or Downloads
```

The [repository](https://github.com/priemskiyyy/nitro-ui-iroh-send) has the whole API, how it works, what happens in the background, measured numbers, and a demo app.

## License

MIT. The prebuilt libraries link iroh, iroh-blobs and the crates they use, under the licences in `THIRD-PARTY-NOTICES.md`.
