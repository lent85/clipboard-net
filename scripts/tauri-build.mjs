import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { resolveBuildVersion } from "./resolve-build-version.mjs";

const info = resolveBuildVersion({ allocate: true });
const tmpConfigPath = path.join(
  os.tmpdir(),
  `clipnet-tauri-version-${process.pid}.json`
);

console.log(
  `[clipnet] Building Tauri bundles with version ${info.version} (source=${info.source}, commit=${info.gitSha}, dirty=${info.isDirty ?? "unknown"})`
);

fs.writeFileSync(
  tmpConfigPath,
  `${JSON.stringify({ version: info.version }, null, 2)}\n`,
  "utf8"
);

const forwardArgs = process.argv.slice(2);
const tauriCli = path.resolve("node_modules/@tauri-apps/cli/tauri.js");
const child = spawn(process.execPath, [tauriCli, "build", "--config", tmpConfigPath, ...forwardArgs], {
  stdio: "inherit",
});

function cleanup() {
  try {
    fs.rmSync(tmpConfigPath, { force: true });
  } catch {
    // Best-effort cleanup of temp config file.
  }
}

child.on("error", (err) => {
  cleanup();
  console.error(`[clipnet] Failed to launch Tauri build: ${err.message}`);
  process.exit(1);
});

child.on("close", (code, signal) => {
  cleanup();
  if (signal) {
    process.exit(1);
  }
  process.exit(code ?? 1);
});
