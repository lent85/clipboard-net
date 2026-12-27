import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const SEMVER_PREFIX_RE = /^(\d+)\.(\d+)\.(\d+)/;
const FULL_SEMVER_RE = /^\d+\.\d+\.\d+([-.+][0-9A-Za-z.-]+)?$/;
const MAX_MSI_PATCH = 65535;
const LOCAL_BUILD_DIR = path.join("target", "build-version");

function localPatch(cwd, base, minimum, allocate) {
  const dir = path.join(cwd, LOCAL_BUILD_DIR);
  const statePath = path.join(dir, "revisions.json");
  const key = `${base.major}.${base.minor}`;
  const readState = () => {
    try {
      const value = JSON.parse(fs.readFileSync(statePath, "utf8"));
      if (!value || typeof value !== "object" || Array.isArray(value) ||
          Object.values(value).some((patch) => !Number.isInteger(patch) || patch < 0 || patch > MAX_MSI_PATCH)) {
        throw new Error("Invalid revision data");
      }
      return value;
    } catch (error) {
      if (error.code === "ENOENT") return {};
      throw new Error(`Cannot read local build revisions at ${statePath}: ${error.message}`);
    }
  };
  const next = (state) => {
    const patch = Math.max(minimum, (state[key] ?? -1) + 1);
    if (patch > MAX_MSI_PATCH) {
      throw new Error(`Local patch version ${patch} exceeds the Windows MSI limit (${MAX_MSI_PATCH}). Increase the base minor version.`);
    }
    return patch;
  };
  if (!allocate) return next(readState());

  fs.mkdirSync(dir, { recursive: true });
  const lockPath = path.join(dir, "revision-lock");
  const deadline = Date.now() + 10000;
  for (;;) {
    try {
      fs.mkdirSync(lockPath);
      break;
    } catch (error) {
      if (error.code !== "EEXIST") throw error;
      if (Date.now() >= deadline) {
        throw new Error(`Timed out waiting for ${lockPath}. Check for another build; if none is running, remove the stale lock directory.`);
      }
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50);
    }
  }
  const tempPath = path.join(dir, `revisions-${process.pid}.tmp`);
  try {
    const state = readState();
    const patch = next(state);
    state[key] = patch;
    fs.writeFileSync(tempPath, `${JSON.stringify(state, null, 2)}\n`);
    fs.renameSync(tempPath, statePath);
    return patch;
  } finally {
    fs.rmSync(tempPath, { force: true });
    fs.rmdirSync(lockPath);
  }
}

function readGit(args, cwd) {
  return execFileSync("git", args, {
    cwd,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  }).trim();
}

function parseSemverTriple(version, label) {
  const match = SEMVER_PREFIX_RE.exec(version);
  if (!match) {
    throw new Error(`Invalid ${label} version "${version}": expected MAJOR.MINOR.PATCH.`);
  }
  return {
    major: Number.parseInt(match[1], 10),
    minor: Number.parseInt(match[2], 10),
    patch: Number.parseInt(match[3], 10),
  };
}

/**
 * Resolve the Tauri package/installer version for local builds and CI workflows.
 * Uses commit count in CI and a persistent local counter for local branch builds,
 * and exact X.Y.Z when building from a v* release tag or explicit override.
 */
export function resolveBuildVersion({ env = process.env, cwd = process.cwd(), allocate = false } = {}) {
  const tauriConfPath = path.join(cwd, "src-tauri", "tauri.conf.json");
  const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
  const baseVersion = String(tauriConf.version ?? "").trim();
  const base = parseSemverTriple(baseVersion, "src-tauri/tauri.conf.json");

  let commitCount = null;
  let gitSha = "unknown";
  let isShallow = false;
  let isDirty = null;

  try {
    const rawCount = readGit(["rev-list", "--count", "HEAD"], cwd);
    const parsedCount = Number.parseInt(rawCount, 10);
    if (Number.isInteger(parsedCount) && parsedCount >= 0) {
      commitCount = parsedCount;
    }
    const sha = readGit(["rev-parse", "--short", "HEAD"], cwd);
    if (sha) {
      gitSha = sha;
    }
    isShallow = readGit(["rev-parse", "--is-shallow-repository"], cwd) === "true";
    isDirty = Boolean(readGit(["status", "--porcelain", "--untracked-files=normal"], cwd));
  } catch (error) {
    if (fs.existsSync(path.join(cwd, ".git"))) {
      throw new Error(`Cannot inspect the Git repository: ${error.message}`);
    }
    // Source archives without .git fall back cleanly to baseVersion.
  }

  const override = env.CLIPNET_VERSION_OVERRIDE?.trim();
  if (override) {
    if (!FULL_SEMVER_RE.test(override)) {
      throw new Error(
        `Invalid CLIPNET_VERSION_OVERRIDE "${override}": expected SemVer (e.g. 0.2.0).`
      );
    }
    const parsed = parseSemverTriple(override, "CLIPNET_VERSION_OVERRIDE");
    return {
      version: override,
      baseVersion,
      major: parsed.major,
      minor: parsed.minor,
      patch: parsed.patch,
      commitCount,
      gitSha,
      source: "override",
      isShallow,
      isDirty,
    };
  }

  const isTagRef =
    env.GITHUB_REF_TYPE === "tag" ||
    Boolean(env.GITHUB_REF?.startsWith("refs/tags/v"));

  if (isTagRef) {
    const rawRefName =
      env.GITHUB_REF_NAME?.trim() ||
      (env.GITHUB_REF?.startsWith("refs/tags/")
        ? env.GITHUB_REF.slice("refs/tags/".length).trim()
        : "");
    const tagVersion = rawRefName.replace(/^v/, "");
    if (!FULL_SEMVER_RE.test(tagVersion)) {
      throw new Error(
        `Invalid release tag version "${rawRefName}": expected vMAJOR.MINOR.PATCH.`
      );
    }
    const parsed = parseSemverTriple(tagVersion, "release tag");
    return {
      version: tagVersion,
      baseVersion,
      major: parsed.major,
      minor: parsed.minor,
      patch: parsed.patch,
      commitCount,
      gitSha,
      source: "tag",
      isShallow,
      isDirty,
    };
  }

  if (commitCount !== null) {
    if (isShallow) {
      process.stderr.write(
        "[clipnet] Warning: git repository is shallow; commit count may be inaccurate. Use fetch-depth: 0 in CI.\n"
      );
    }
    const local = !env.CI;
    const patch = local
      ? localPatch(cwd, base, base.patch + commitCount, allocate)
      : base.patch + commitCount;
    if (patch > MAX_MSI_PATCH) {
      throw new Error(
        `Resolved patch version ${patch} exceeds Windows MSI 16-bit limit (${MAX_MSI_PATCH}). The versioning scheme must be revised before producing another MSI.`
      );
    }
    return {
      version: `${base.major}.${base.minor}.${patch}`,
      baseVersion,
      major: base.major,
      minor: base.minor,
      patch,
      commitCount,
      gitSha,
      source: local ? "local-revision" : "commit-count",
      isShallow,
      isDirty,
    };
  }

  return {
    version: baseVersion,
    baseVersion,
    major: base.major,
    minor: base.minor,
    patch: base.patch,
    commitCount,
    gitSha,
    source: "base",
    isShallow,
    isDirty,
  };
}

function runCli(argv) {
  let writeConfigPath = null;
  let writeGithubEnv = false;
  let prebuiltUi = false;
  let asJson = false;
  let allocate = false;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--write-config") {
      const next = argv[i + 1];
      if (!next) {
        throw new Error("--write-config requires a file path.");
      }
      writeConfigPath = next;
      i += 1;
    } else if (arg === "--prebuilt-ui") {
      prebuiltUi = true;
    } else if (arg === "--github-env") {
      writeGithubEnv = true;
    } else if (arg === "--json") {
      asJson = true;
    } else if (arg === "--allocate") {
      allocate = true;
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }

  const info = resolveBuildVersion({ allocate });

  if (writeConfigPath) {
    const absPath = path.resolve(process.cwd(), writeConfigPath);
    const config = { version: info.version };
    if (prebuiltUi) {
      fs.accessSync(path.resolve("dist/index.html"));
      config.build = { beforeBuildCommand: null };
    }
    fs.mkdirSync(path.dirname(absPath), { recursive: true });
    fs.writeFileSync(
      absPath,
      `${JSON.stringify(config, null, 2)}\n`,
      "utf8"
    );
  }

  if (writeGithubEnv && process.env.GITHUB_ENV) {
    const lines = [
      `CLIPNET_BUILD_VERSION=${info.version}`,
      `CLIPNET_GIT_SHA=${info.gitSha}`,
      `CLIPNET_COMMIT_COUNT=${info.commitCount ?? 0}`,
      `CLIPNET_VERSION_SOURCE=${info.source}`,
    ];
    fs.appendFileSync(process.env.GITHUB_ENV, `${lines.join("\n")}\n`, "utf8");
  }

  if (asJson) {
    process.stdout.write(`${JSON.stringify(info, null, 2)}\n`);
  } else {
    process.stdout.write(`${info.version}\n`);
  }
}

const isEntrypoint =
  Boolean(process.argv[1]) &&
  import.meta.url === pathToFileURL(fs.realpathSync(process.argv[1])).href;

if (isEntrypoint) {
  runCli(process.argv.slice(2));
}
