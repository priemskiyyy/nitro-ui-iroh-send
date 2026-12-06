#!/usr/bin/env node
// Writes package/THIRD-PARTY-NOTICES.md: every crate the iOS and Android libraries link, with its licence and the
// licence texts it ships. The libraries carry their code, so the npm package has to carry their notices. Macros run
// only while building, so `cargo tree` leaves them and the crates only they use out. Each target the package has a
// library for is asked, as some crates are linked only for some: on Android, ndk-context finds the JVM for iroh. Run
// it after changing Cargo.lock.

import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const output = join(root, "package", "THIRD-PARTY-NOTICES.md");

// Never coloured: CI asks cargo for colour, which wraps `cargo tree`'s (*) marks in escape codes, and the lines with
// them would no longer name a crate.
const cargo = (args) =>
  execFileSync("cargo", [...args, "--locked", "--color", "never"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 1 << 26,
  });

const targets = [
  "aarch64-apple-ios",
  "aarch64-apple-ios-sim",
  "x86_64-apple-ios",
  "aarch64-linux-android",
  "x86_64-linux-android",
];

const linked = new Set(
  targets.flatMap((target) =>
    cargo([
      "tree",
      "-e",
      "normal,no-proc-macro",
      "--target",
      target,
      "--prefix",
      "none",
      "--format",
      "{p}",
    ])
      .split("\n")
      .map((line) => line.replace(" (*)", "").trim())
      .filter((line) => line.length > 0 && !line.startsWith("iroh_send_core "))
  )
);

const metadata = JSON.parse(cargo(["metadata", "--format-version", "1"]));

const mitLicence = (authors) =>
  [
    "MIT License",
    "",
    `Copyright (c) ${authors}`,
    "",
    "Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated",
    'documentation files (the "Software"), to deal in the Software without restriction, including without limitation the',
    "rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to",
    "permit persons to whom the Software is furnished to do so, subject to the following conditions:",
    "",
    "The above copyright notice and this permission notice shall be included in all copies or substantial portions of",
    "the Software.",
    "",
    'THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE',
    "WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR",
    "COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR",
    "OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.",
  ].join("\n");

const isLicenceFile = (name) => /^(licen[cs]e|copying|notice)/i.test(name);

const crates = metadata.packages
  .filter((item) => linked.has(`${item.name} v${item.version}`))
  .toSorted(
    (first, second) =>
      first.name.localeCompare(second.name) ||
      first.version.localeCompare(second.version)
  )
  .map((item) => {
    const directory = dirname(item.manifest_path);
    return {
      name: item.name,
      version: item.version,
      licence: item.license ?? "see its repository",
      authors: item.authors.join(", ") || `the ${item.name} authors`,
      repository: item.repository ?? `https://crates.io/crates/${item.name}`,
      texts: readdirSync(directory)
        .filter(isLicenceFile)
        .toSorted()
        .map((file) => readFileSync(join(directory, file), "utf8").trim()),
    };
  });

if (crates.length !== linked.size) {
  throw new Error(
    `cargo tree lists ${String(linked.size)} crates, but cargo metadata has ${String(crates.length)}.`
  );
}

// Many crates, iroh's among them, ship no licence file. The Apache License's text is the same for every
// project, so theirs is the copy another crate ships. The MIT License's differs only in its copyright line, which
// names the authors the crate's manifest lists.
const apache = crates
  .flatMap((crate) => crate.texts)
  .find((text) => text.includes("Version 2.0, January 2004"));
for (const crate of crates.filter((item) => item.texts.length === 0)) {
  if (apache !== undefined && crate.licence.includes("Apache-2.0")) {
    crate.texts = [apache];
    continue;
  }
  if (!crate.licence.includes("MIT")) {
    throw new Error(
      `No licence file in ${crate.name}. Add its text by hand before publishing.`
    );
  }
  crate.texts = [mitLicence(crate.authors)];
}

// Many crates ship the very same text, so each text is written once, with the crates it comes with.
const texts = new Map();
for (const crate of crates) {
  for (const text of crate.texts) {
    const users = texts.get(text) ?? [];
    users.push(`${crate.name} ${crate.version}`);
    texts.set(text, users);
  }
}
const numbers = new Map(
  [...texts.keys()].map((text, index) => [text, index + 1])
);

const rows = crates.map((crate) => {
  const references = crate.texts.map(
    (text) =>
      `[${String(numbers.get(text))}](#text-${String(numbers.get(text))})`
  );
  return `| [${crate.name}](${crate.repository}) | ${crate.version} | ${crate.licence} | ${references.join(", ")} |`;
});

const sections = [...texts].map(([text, users]) =>
  [
    `### Text ${String(numbers.get(text))}`,
    "",
    `For ${users.join(", ")}.`,
    "",
    "```",
    text,
    "```",
  ].join("\n")
);

writeFileSync(
  output,
  [
    "# Third-party notices",
    "",
    "`Frameworks/IrohSendCore.xcframework` and the libraries in `android/libs` are built from this package's Rust code, and link the crates below.",
    "`scripts/third-party-notices.mjs` writes this file from Cargo.lock.",
    "",
    "| Crate | Version | Licence | Text |",
    "| ----- | ------- | ------- | ---- |",
    ...rows,
    "",
    "## Licence texts",
    "",
    sections.join("\n\n"),
    "",
  ].join("\n")
);
console.log(
  `${String(crates.length)} crates and ${String(texts.size)} texts in ${output}`
);
