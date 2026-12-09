// Builds the release launcher and installer (`npm run release`) without the builder's own
// folders in the exe. Rust keeps the source path of every crate for panic messages, and
// those paths name the Windows user (C:\Users\<name>\.cargo\registry\...). This maps the
// Cargo home and this folder to neutral names before `tauri build`.
import { spawnSync } from "node:child_process";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = resolve(fileURLToPath(new URL("..", import.meta.url)));
const cargoHome = process.env.CARGO_HOME || join(homedir(), ".cargo");
const rustupHome = process.env.RUSTUP_HOME || join(homedir(), ".rustup");
const maps = [
  [cargoHome, "cargo"],
  [rustupHome, "rustup"],
  [here, "launcher"],
  [homedir(), "home"],
];
const flags = maps.map(([from, to]) => `--remap-path-prefix=${from}=${to}`).join(" ");
const env = {
  ...process.env,
  RUSTFLAGS: [process.env.RUSTFLAGS, flags].filter(Boolean).join(" "),
  // The tauri CLI stops on `--ci` when CI is "1".
  CI: "true",
};
const run = spawnSync("npx", ["tauri", "build", ...process.argv.slice(2)], { cwd: here, env, stdio: "inherit", shell: true });
process.exit(run.status ?? 1);
