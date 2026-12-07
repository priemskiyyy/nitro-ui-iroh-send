// Builds the app in Release for a connected iPhone, signed with your Apple developer team, then
// installs and opens it. NitroUI's CLI runs apps on simulators only.
//
//   pnpm device <team ID> [device ID] [--no-launch]
//
// --no-launch installs it without opening it, for a phone someone is using.
// The team ID is in Xcode under Settings, Accounts, or at developer.apple.com/account. Without a
// device ID, the iPhone that's connected is used, and `xcrun devicectl list devices` lists them. The
// app's bundle identifier gets the team ID at its end, as an identifier is registered to one team.

import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));

const run = (command, ...args) => {
  const result = spawnSync(command, args, { cwd: root, stdio: "inherit" });
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
};

/** The connected iPhones, as devicectl lists them. */
const connectedPhones = () => {
  const directory = mkdtempSync(join(tmpdir(), "devices-"));
  const output = join(directory, "devices.json");
  try {
    const result = spawnSync(
      "xcrun",
      ["devicectl", "list", "devices", "--json-output", output, "--quiet"],
      {
        stdio: ["ignore", "ignore", "inherit"],
      }
    );
    if (result.status !== 0) {
      return [];
    }
    const { result: listed } = JSON.parse(readFileSync(output, "utf8"));
    // A paired phone on a cable, which devicectl connects to when it's used, or one it's connected to
    // over the network. Simulators are listed too.
    return listed.devices.filter(
      ({ hardwareProperties: hardware, connectionProperties: connection }) =>
        hardware?.platform === "iOS" &&
        hardware.reality !== "simulated" &&
        connection?.pairingState === "paired" &&
        (connection.transportType === "wired" ||
          connection.tunnelState === "connected")
    );
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
};

const chosenDevice = (given) => {
  if (given !== undefined) {
    return given;
  }
  const phones = connectedPhones();
  if (phones.length === 1) {
    return phones[0].hardwareProperties.udid;
  }
  console.error(
    phones.length === 0
      ? "No iPhone is connected. Connect one by cable, unlock it and trust this Mac."
      : "More than one iPhone is connected: name one with its device ID."
  );
  return process.exit(1);
};

const NO_LAUNCH = "--no-launch";
const commandLine = process.argv.slice(2);
const isLaunching = !commandLine.includes(NO_LAUNCH);
const [team, given] = commandLine.filter((argument) => argument !== NO_LAUNCH);
if (team === undefined) {
  console.error(`Usage: pnpm device <team ID> [device ID] [${NO_LAUNCH}]`);
  process.exit(1);
}
const device = chosenDevice(given);
const bundle = `com.example.irohsenddemo.${team.toLowerCase()}`;
const derived = join(root, ".nitro/build-device");

run(
  "xcodebuild",
  ...[
    "-project",
    "ios/NitroUI.xcodeproj",
    "-scheme",
    "NitroUI",
    "-configuration",
    "Release",
  ],
  ...[
    "-destination",
    `platform=iOS,id=${device}`,
    "-derivedDataPath",
    derived,
    "-allowProvisioningUpdates",
  ],
  `DEVELOPMENT_TEAM=${team}`,
  `PRODUCT_BUNDLE_IDENTIFIER=${bundle}`,
  "build"
);
const products = join(derived, "Build/Products/Release-iphoneos");
const app = readdirSync(products).find((name) => name.endsWith(".app"));
if (app === undefined) {
  console.error(`No app was built in ${products}.`);
  process.exit(1);
}
run(
  "xcrun",
  "devicectl",
  "device",
  "install",
  "app",
  "--device",
  device,
  join(products, app)
);
if (isLaunching) {
  run(
    "xcrun",
    "devicectl",
    "device",
    "process",
    "launch",
    "--device",
    device,
    bundle
  );
}
