import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { resolveBuildVersion } from "./resolve-build-version.mjs";

const git = (cwd, ...args) =>
  execFileSync("git", args, { cwd, stdio: "pipe", encoding: "utf8" });

test("local revisions advance for uncommitted changes and concurrent builds", async () => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "clipnet-version-"));
  try {
    fs.mkdirSync(path.join(cwd, "src-tauri"));
    fs.writeFileSync(path.join(cwd, "src-tauri", "tauri.conf.json"), '{"version":"0.1.0"}');
    fs.writeFileSync(path.join(cwd, ".gitignore"), "target/\n");
    git(cwd, "init");
    git(cwd, "add", ".");
    git(cwd, "-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-m", "fixture");
    const env = { ...process.env, CI: "", GITHUB_REF: "", GITHUB_REF_TYPE: "", CLIPNET_VERSION_OVERRIDE: "" };

    const initial = resolveBuildVersion({ cwd, env, allocate: true });
    assert.equal(initial.version, "0.1.1");
    fs.writeFileSync(path.join(cwd, "new-source.txt"), "change");
    const preview = resolveBuildVersion({ cwd, env });
    assert.equal(preview.isDirty, true);
    assert.equal(preview.version, "0.1.2");
    assert.equal(resolveBuildVersion({ cwd, env }).version, preview.version);

    const cli = path.resolve("scripts/resolve-build-version.mjs");
    const build = () => new Promise((resolve, reject) => {
      const child = spawn(process.execPath, [cli, "--json", "--allocate"], { cwd, env });
      let output = "";
      let errors = "";
      child.stdout.on("data", (chunk) => { output += chunk; });
      child.stderr.on("data", (chunk) => { errors += chunk; });
      child.on("error", reject);
      child.on("close", (code) => code === 0 ? resolve(JSON.parse(output)) : reject(new Error(errors)));
    });
    const versions = await Promise.all([build(), build(), build()]);
    assert.deepEqual(versions.map((info) => info.patch).sort((a, b) => a - b), [2, 3, 4]);
    assert.equal(resolveBuildVersion({ cwd, env }).version, "0.1.5");

    git(cwd, "add", "new-source.txt");
    git(cwd, "-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-m", "change");
    assert.equal(resolveBuildVersion({ cwd, env, allocate: true }).version, "0.1.5");
    assert.equal(resolveBuildVersion({ cwd, env: { ...env, CI: "true" } }).version, "0.1.2");
    assert.equal(resolveBuildVersion({ cwd, env: { ...env, CLIPNET_VERSION_OVERRIDE: "0.2.0" }, allocate: true }).version, "0.2.0");
    assert.equal(resolveBuildVersion({ cwd, env: { ...env, GITHUB_REF: "refs/tags/v0.3.0" }, allocate: true }).version, "0.3.0");
    assert.equal(resolveBuildVersion({ cwd, env }).version, "0.1.6");
  } finally {
    fs.rmSync(cwd, { recursive: true, force: true });
  }
});
