# Working on nitro-ui-iroh-send

Read the README first: it says what each folder holds and how to build and test.

## Checks

Run what covers the change before calling it done:

- Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. After changing the crate, `scripts/build-ios.sh` and `scripts/build-android.sh`, since the module links the built libraries, not the source. After changing the C header, delete `example/.nitro/build`, or Xcode builds against stale precompiled modules. After upgrading NitroUI, delete `example/.nitro/build` and `example/.nitro/android` too: their caches keep compiling the old version's native code, and the Android app crashes at launch.
- TypeScript: `pnpm typecheck`, `pnpm lint`, `pnpm format:check` from the root. After changing a `.nitro.ts` spec, `pnpm exec nitro-ui prepare` in `example/` generates the bindings again.
- Native: run the in-app tests on a simulator (`cd example && pnpm test --device <UDID>`) and on an emulator (`pnpm test:android --device <serial>`).
- A new test has to fail first: break the code it covers and watch it fail.
- Test files are 200 MB on simulators and emulators. Check free space before writing bigger ones on a phone, and delete them after.

## Style

- Comments say why, not what. Names are full words, and booleans start with is, has, should, can, was or did.
- No switch, no else-if chains: early returns, and an if-chain over a union ends in `assertUnreachable`. No `??=`, `||=` or `&&=`, no `readonly`, and union values are UPPER_CASE.
- TypeScript: one component per file, typed `React.FunctionComponent<Props>` and exported as default; hooks first, then guards, then one return. No `useMemo`, `useCallback` or `memo`, since NitroUI runs the React Compiler. Data from the native side goes through a schema. Imports from `src` are absolute, like `hooks/useAutoSave`.
- Rust: clippy's pedantic lints, every `allow` says why, and every `unsafe` block has a `// SAFETY:` comment. Tests go through the C functions only, and their names are sentences.
- Swift follows the Nitro module rules: `final` classes, one type per file, extensions in `Type+name.swift`, and UIKit only on the main thread. Kotlin keeps the same shape, and Android APIs on the main thread.
- Commit messages are one plain sentence, with a body that says why.
