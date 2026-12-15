#!/usr/bin/env node
/**
 * Fetch official Android SDK Platform-Tools (`adb`) and `scrcpy-server`
 * sidecar artifacts for TV Studio (Tauri v2).
 *
 * Zero external npm dependencies (uses Node 18+ built-in fetch, node:crypto,
 * node:fs, and platform archive extractor: unzip on POSIX, Expand-Archive on Windows).
 *
 * Usage:
 *   node scripts/fetch-sidecars.mjs [options]
 *
 * Options:
 *   --target <triple|all>   Rust target triple (default: current host)
 *                           Supported: aarch64-apple-darwin,
 *                                      x86_64-apple-darwin,
 *                                      x86_64-pc-windows-msvc,
 *                                      x86_64-unknown-linux-gnu,
 *                                      all
 *   --scrcpy-version <ver>  Pinned scrcpy version tag (default: v5.1)
 *   --skip-adb              Skip downloading Android Platform-Tools (`adb`)
 *   --skip-scrcpy           Skip downloading `scrcpy-server`
 *   --no-verify             Skip SHA-256 verification for scrcpy-server
 *   --force                 Re-download even if destination files already exist
 *   --dry-run               Print plan, URLs, and paths without downloading or writing
 *   --help, -h              Show this help text
 *
 * Licensing:
 *   See THIRD_PARTY_NOTICES.md before redistributing fetched binaries.
 */

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);
const REPO_ROOT = resolve(__dirname, "..");

const BINARIES_DIR = join(REPO_ROOT, "src-tauri", "binaries");
const RESOURCES_DIR = join(REPO_ROOT, "src-tauri", "resources");

const DEFAULT_SCRCPY_VERSION = "v5.1";
const SCRCPY_VERSION_RE = /^v\d+\.\d+(?:\.\d+)?$/;
const SCRCPY_SHA256_BY_VERSION = {
  // Official release SHA-256 for Genymobile/scrcpy v5.1 `scrcpy-server-v5.1`
  "v5.1": "7adb82c9634e015df3b34d7eef44a2a0fde4cd2a5d302a886e438e47f15c1739",
};

const MAX_REDIRECTS = 5;
const PLATFORM_TOOLS_ALLOWED_HOSTS = new Set(["dl.google.com"]);
const PLATFORM_TOOLS_MAX_BYTES = 100 * 1024 * 1024; // 100 MiB
const PLATFORM_TOOLS_TIMEOUT_MS = 60_000;

const SCRCPY_ALLOWED_HOSTS = new Set([
  "github.com",
  "objects.githubusercontent.com",
  "release-assets.githubusercontent.com",
]);
const SCRCPY_MAX_BYTES = 10 * 1024 * 1024; // 10 MiB
const SCRCPY_TIMEOUT_MS = 30_000;

const PLATFORM_TOOLS_URLS = {
  darwin: "https://dl.google.com/android/repository/platform-tools-latest-darwin.zip",
  windows: "https://dl.google.com/android/repository/platform-tools-latest-windows.zip",
  linux: "https://dl.google.com/android/repository/platform-tools-latest-linux.zip",
};

const TARGET_SPECS = {
  "aarch64-apple-darwin": {
    platform: "darwin",
    zipUrl: PLATFORM_TOOLS_URLS.darwin,
    adbArchiveEntry: "platform-tools/adb",
    adbDestName: "adb-aarch64-apple-darwin",
    extraEntries: [],
    executable: true,
    note: "Google ships a universal (arm64 + x86_64) macOS adb binary.",
  },
  "x86_64-apple-darwin": {
    platform: "darwin",
    zipUrl: PLATFORM_TOOLS_URLS.darwin,
    adbArchiveEntry: "platform-tools/adb",
    adbDestName: "adb-x86_64-apple-darwin",
    extraEntries: [],
    executable: true,
    note: "Google ships a universal (arm64 + x86_64) macOS adb binary.",
  },
  "x86_64-pc-windows-msvc": {
    platform: "windows",
    zipUrl: PLATFORM_TOOLS_URLS.windows,
    adbArchiveEntry: "platform-tools/adb.exe",
    adbDestName: "adb-x86_64-pc-windows-msvc.exe",
    extraEntries: [
      {
        archiveEntry: "platform-tools/AdbWinApi.dll",
        destName: "AdbWinApi.dll",
      },
      {
        archiveEntry: "platform-tools/AdbWinUsbApi.dll",
        destName: "AdbWinUsbApi.dll",
      },
    ],
    executable: false,
    note: "Copies AdbWinApi.dll and AdbWinUsbApi.dll alongside adb-x86_64-pc-windows-msvc.exe (required at runtime on Windows).",
  },
  "x86_64-unknown-linux-gnu": {
    platform: "linux",
    zipUrl: PLATFORM_TOOLS_URLS.linux,
    adbArchiveEntry: "platform-tools/adb",
    adbDestName: "adb-x86_64-unknown-linux-gnu",
    extraEntries: [],
    executable: true,
    note: "Official Google Linux x86_64 platform-tools adb binary. (ARM64 Linux is not prebuilt by Google; TV Studio falls back to system adb on ARM64 Linux.)",
  },
};

function printHelp() {
  console.log(`TV Studio sidecar fetcher

Usage:
  node scripts/fetch-sidecars.mjs [options]

Options:
  --target <triple|all>   Target triple (default: auto-detect host)
                          Values: ${Object.keys(TARGET_SPECS).join(", ")}, all
  --scrcpy-version <ver>  scrcpy release tag (default: ${DEFAULT_SCRCPY_VERSION})
  --skip-adb              Skip downloading Android SDK Platform-Tools (adb)
  --skip-scrcpy           Skip downloading scrcpy-server jar
  --no-verify             Skip SHA-256 verification for scrcpy-server
  --force                 Overwrite existing files
  --dry-run               Print download plan without network calls or file writes
  --help, -h              Show help
`);
}

function detectHostTarget() {
  const { platform, arch } = process;
  if (platform === "darwin" && arch === "arm64") return "aarch64-apple-darwin";
  if (platform === "darwin" && arch === "x64") return "x86_64-apple-darwin";
  if (platform === "win32" && arch === "x64") return "x86_64-pc-windows-msvc";
  if (platform === "linux" && arch === "x64") return "x86_64-unknown-linux-gnu";
  throw new Error(
    `Unsupported host platform/arch (${platform}/${arch}). Pass --target explicitly.`
  );
}

function parseArgs(argv) {
  const options = {
    target: null,
    scrcpyVersion: DEFAULT_SCRCPY_VERSION,
    skipAdb: false,
    skipScrcpy: false,
    verify: true,
    force: false,
    dryRun: false,
    help: false,
  };

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg === "--dry-run") {
      options.dryRun = true;
    } else if (arg === "--force") {
      options.force = true;
    } else if (arg === "--skip-adb") {
      options.skipAdb = true;
    } else if (arg === "--skip-scrcpy") {
      options.skipScrcpy = true;
    } else if (arg === "--no-verify") {
      options.verify = false;
    } else if (arg === "--target") {
      const value = argv[++i];
      if (!value) throw new Error("Missing value for --target");
      options.target = value;
    } else if (arg.startsWith("--target=")) {
      options.target = arg.slice("--target=".length);
    } else if (arg === "--scrcpy-version") {
      const value = argv[++i];
      if (!value) throw new Error("Missing value for --scrcpy-version");
      options.scrcpyVersion = value.startsWith("v") ? value : `v${value}`;
    } else if (arg.startsWith("--scrcpy-version=")) {
      const value = arg.slice("--scrcpy-version=".length);
      options.scrcpyVersion = value.startsWith("v") ? value : `v${value}`;
    } else {
      throw new Error(`Unknown option: ${arg}`);
    }
  }

  if (!SCRCPY_VERSION_RE.test(options.scrcpyVersion)) {
    throw new Error(
      `Invalid --scrcpy-version '${options.scrcpyVersion}'. Expected format like v5.1 or 5.1.`
    );
  }

  return options;
}

function resolveTargets(targetArg) {
  if (!targetArg) {
    return [detectHostTarget()];
  }
  if (targetArg === "all") {
    return Object.keys(TARGET_SPECS);
  }
  if (!TARGET_SPECS[targetArg]) {
    throw new Error(
      `Unsupported target '${targetArg}'. Expected one of: ${Object.keys(TARGET_SPECS).join(", ")}, all`
    );
  }
  return [targetArg];
}

function sha256Buffer(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

function validateDownloadUrl(rawUrl, allowedHosts) {
  let parsed;
  try {
    parsed = new URL(rawUrl);
  } catch {
    throw new Error(`Invalid download URL: ${rawUrl}`);
  }
  if (parsed.protocol !== "https:") {
    throw new Error(`Refusing non-HTTPS download URL: ${parsed.href}`);
  }
  const hostname = parsed.hostname.toLowerCase();
  if (!allowedHosts.has(hostname)) {
    throw new Error(
      `Refusing download from non-allowlisted host '${hostname}' (${parsed.href})`
    );
  }
  return parsed.href;
}

async function downloadToBuffer(url, { allowedHosts, maxBytes, timeoutMs }) {
  let currentUrl = validateDownloadUrl(url, allowedHosts);

  for (let redirects = 0; redirects <= MAX_REDIRECTS; redirects += 1) {
    console.log(`Downloading: ${currentUrl}`);
    const response = await fetch(currentUrl, {
      redirect: "manual",
      signal: AbortSignal.timeout(timeoutMs),
    });

    if (
      response.status === 301 ||
      response.status === 302 ||
      response.status === 303 ||
      response.status === 307 ||
      response.status === 308
    ) {
      const location = response.headers.get("location");
      if (!location) {
        throw new Error(`Redirect HTTP ${response.status} missing Location header for ${currentUrl}`);
      }
      if (redirects === MAX_REDIRECTS) {
        throw new Error(`Too many redirects (>${MAX_REDIRECTS}) downloading ${url}`);
      }
      const nextUrl = new URL(location, currentUrl).href;
      currentUrl = validateDownloadUrl(nextUrl, allowedHosts);
      continue;
    }

    if (!response.ok) {
      throw new Error(`HTTP ${response.status} ${response.statusText} fetching ${currentUrl}`);
    }

    const contentLengthHeader = response.headers.get("content-length");
    if (contentLengthHeader) {
      const declaredLength = Number.parseInt(contentLengthHeader, 10);
      if (Number.isFinite(declaredLength) && declaredLength > maxBytes) {
        throw new Error(
          `Response size ${formatBytes(declaredLength)} exceeds limit ${formatBytes(maxBytes)} for ${currentUrl}`
        );
      }
    }

    if (!response.body) {
      throw new Error(`Empty response body fetching ${currentUrl}`);
    }

    const reader = response.body.getReader();
    const chunks = [];
    let totalBytes = 0;
    try {
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        totalBytes += value.byteLength;
        if (totalBytes > maxBytes) {
          await reader.cancel();
          throw new Error(
            `Download exceeded max allowed size (${formatBytes(maxBytes)}) for ${currentUrl}`
          );
        }
        chunks.push(Buffer.from(value));
      }
    } finally {
      reader.releaseLock();
    }

    return Buffer.concat(chunks, totalBytes);
  }

  throw new Error(`Exceeded redirect limit downloading ${url}`);
}

function assertRegularExtractedFile(destDir, entry, fullPath) {
  const rel = relative(resolve(destDir), resolve(fullPath));
  if (!rel || rel.startsWith("..") || rel.includes("/../") || rel.includes("\\..\\")) {
    throw new Error(`Refusing extracted entry escaping temp dir: ${entry}`);
  }
  const st = lstatSync(fullPath);
  if (st.isSymbolicLink() || !st.isFile()) {
    throw new Error(`Refusing non-regular or symlink extracted entry: ${entry}`);
  }
}

function extractZipEntries(zipPath, entries, destDir) {
  if (process.platform === "win32") {
    // Use PowerShell Expand-Archive into a clean temp folder, then copy requested entries.
    const extractDir = join(destDir, "_expanded");
    mkdirSync(extractDir, { recursive: true });
    const escapePs = (value) => value.replace(/'/g, "''");
    execFileSync(
      "powershell.exe",
      [
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        `Expand-Archive -LiteralPath '${escapePs(zipPath)}' -DestinationPath '${escapePs(extractDir)}' -Force`,
      ],
      { stdio: "inherit" }
    );

    const extracted = {};
    for (const entry of entries) {
      const normalized = entry.replace(/\//g, "\\");
      const fullPath = join(extractDir, normalized);
      if (!existsSync(fullPath)) {
        throw new Error(`Expected archive entry not found: ${entry}`);
      }
      assertRegularExtractedFile(extractDir, entry, fullPath);
      extracted[entry] = fullPath;
    }
    return extracted;
  }

  // POSIX: extract only the explicit archive entries (prevents unexpected paths / zip-slip).
  execFileSync("unzip", ["-oq", zipPath, ...entries, "-d", destDir], {
    stdio: "inherit",
  });

  const extracted = {};
  for (const entry of entries) {
    const fullPath = join(destDir, entry);
    if (!existsSync(fullPath)) {
      throw new Error(`Expected archive entry not found: ${entry}`);
    }
    assertRegularExtractedFile(destDir, entry, fullPath);
    extracted[entry] = fullPath;
  }
  return extracted;
}

function printLicenseNotice() {
  console.log("");
  console.log("=== Third-Party License Notice ===");
  console.log("1. Android SDK Platform-Tools (`adb`, `AdbWinApi.dll`, `AdbWinUsbApi.dll`)");
  console.log("   Source:  https://developer.android.com/tools/releases/platform-tools");
  console.log("   License: Android Software Development Kit License Agreement / Apache-2.0");
  console.log("   Terms:   https://developer.android.com/studio/terms");
  console.log("2. scrcpy-server (Genymobile/scrcpy)");
  console.log("   Source:  https://github.com/Genymobile/scrcpy");
  console.log("   License: Apache License 2.0");
  console.log("See THIRD_PARTY_NOTICES.md for full attribution requirements.");
}

async function fetchAdbForTargets(targets, options, tempRoot) {
  const byPlatform = new Map();
  for (const target of targets) {
    const spec = TARGET_SPECS[target];
    if (!byPlatform.has(spec.platform)) {
      byPlatform.set(spec.platform, []);
    }
    byPlatform.get(spec.platform).push({ target, spec });
  }

  for (const [platform, items] of byPlatform.entries()) {
    const zipUrl = items[0].spec.zipUrl;
    const neededItems = items.filter(({ spec }) => {
      const adbDest = join(BINARIES_DIR, spec.adbDestName);
      const extrasExist = spec.extraEntries.every((extra) =>
        existsSync(join(BINARIES_DIR, extra.destName))
      );
      if (!options.force && existsSync(adbDest) && extrasExist) {
        console.log(`Skipping existing adb sidecar for ${spec.adbDestName} (use --force to re-download).`);
        return false;
      }
      return true;
    });

    if (neededItems.length === 0) continue;

    if (options.dryRun) {
      console.log(`[dry-run] Would download platform-tools (${platform}):`);
      console.log(`          URL: ${zipUrl}`);
      for (const { target, spec } of neededItems) {
        console.log(`          Target: ${target}`);
        console.log(`            -> ${spec.adbArchiveEntry} => ${join(BINARIES_DIR, spec.adbDestName)}`);
        for (const extra of spec.extraEntries) {
          console.log(`            -> ${extra.archiveEntry} => ${join(BINARIES_DIR, extra.destName)}`);
        }
        console.log(`            Note: ${spec.note}`);
      }
      continue;
    }

    mkdirSync(BINARIES_DIR, { recursive: true });
    const zipBuffer = await downloadToBuffer(zipUrl, {
      allowedHosts: PLATFORM_TOOLS_ALLOWED_HOSTS,
      maxBytes: PLATFORM_TOOLS_MAX_BYTES,
      timeoutMs: PLATFORM_TOOLS_TIMEOUT_MS,
    });
    const zipPath = join(tempRoot, `platform-tools-${platform}.zip`);
    writeFileSync(zipPath, zipBuffer);
    console.log(`Downloaded ${formatBytes(zipBuffer.length)} (sha256: ${sha256Buffer(zipBuffer)})`);

    const uniqueEntries = new Set();
    for (const { spec } of neededItems) {
      uniqueEntries.add(spec.adbArchiveEntry);
      for (const extra of spec.extraEntries) {
        uniqueEntries.add(extra.archiveEntry);
      }
    }

    const extractDir = join(tempRoot, `extract-${platform}`);
    mkdirSync(extractDir, { recursive: true });
    const extracted = extractZipEntries(zipPath, [...uniqueEntries], extractDir);

    for (const { spec } of neededItems) {
      const adbDest = join(BINARIES_DIR, spec.adbDestName);
      copyFileSync(extracted[spec.adbArchiveEntry], adbDest);
      if (spec.executable && process.platform !== "win32") {
        chmodSync(adbDest, 0o755);
      }
      console.log(`Installed: ${adbDest} (${formatBytes(statSync(adbDest).size)})`);

      for (const extra of spec.extraEntries) {
        const extraDest = join(BINARIES_DIR, extra.destName);
        copyFileSync(extracted[extra.archiveEntry], extraDest);
        console.log(`Installed: ${extraDest} (${formatBytes(statSync(extraDest).size)})`);
      }
    }
  }
}

async function fetchScrcpyServer(options) {
  const version = options.scrcpyVersion;
  const assetName = `scrcpy-server-${version}`;
  const url = `https://github.com/Genymobile/scrcpy/releases/download/${version}/${assetName}`;
  const destPath = join(RESOURCES_DIR, "scrcpy-server.jar");
  const expectedSha256 = SCRCPY_SHA256_BY_VERSION[version] ?? null;

  if (!options.force && existsSync(destPath)) {
    console.log(`Skipping existing scrcpy-server at ${destPath} (use --force to re-download).`);
    return;
  }

  if (options.verify && !expectedSha256) {
    throw new Error(
      `No pinned SHA-256 registered for scrcpy ${version}. Pin its checksum in SCRCPY_SHA256_BY_VERSION or pass --no-verify explicitly.`
    );
  }

  if (options.dryRun) {
    console.log("[dry-run] Would download scrcpy-server:");
    console.log(`          Version: ${version}`);
    console.log(`          URL: ${url}`);
    console.log(`          -> ${destPath}`);
    if (options.verify && expectedSha256) {
      console.log(`          Verify SHA-256: ${expectedSha256}`);
    } else {
      console.log("          Verify SHA-256: skipped (--no-verify)");
    }
    return;
  }

  mkdirSync(RESOURCES_DIR, { recursive: true });
  const buffer = await downloadToBuffer(url, {
    allowedHosts: SCRCPY_ALLOWED_HOSTS,
    maxBytes: SCRCPY_MAX_BYTES,
    timeoutMs: SCRCPY_TIMEOUT_MS,
  });
  const actualSha256 = sha256Buffer(buffer);

  if (options.verify) {
    if (actualSha256 !== expectedSha256) {
      throw new Error(
        `SHA-256 mismatch for ${assetName}!\n  expected: ${expectedSha256}\n  actual:   ${actualSha256}`
      );
    }
    console.log(`Verified SHA-256 for ${assetName}: ${actualSha256}`);
  } else {
    console.warn(
      `Warning: SHA-256 verification skipped (--no-verify). Computed ${assetName} SHA-256: ${actualSha256}`
    );
  }

  writeFileSync(destPath, buffer);
  console.log(`Installed: ${destPath} (${formatBytes(buffer.length)})`);
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    printHelp();
    return;
  }

  const targets = resolveTargets(options.target);
  console.log(
    `TV Studio sidecar setup (${options.dryRun ? "dry-run" : "live"}) — targets: ${targets.join(", ")}`
  );

  const tempRoot = options.dryRun ? null : mkdtempSync(join(tmpdir(), "tv-studio-sidecars-"));
  try {
    if (!options.skipAdb) {
      await fetchAdbForTargets(targets, options, tempRoot);
    } else {
      console.log("Skipping adb (--skip-adb).");
    }

    if (!options.skipScrcpy) {
      await fetchScrcpyServer(options);
    } else {
      console.log("Skipping scrcpy-server (--skip-scrcpy).");
    }
  } finally {
    if (tempRoot && existsSync(tempRoot)) {
      rmSync(tempRoot, { recursive: true, force: true });
    }
  }

  printLicenseNotice();
}

main().catch((err) => {
  console.error(`Error: ${err instanceof Error ? err.message : String(err)}`);
  process.exit(1);
});
