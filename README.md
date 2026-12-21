<h1 align="center">
  <img src="docs/tv-studio.svg" alt="TV Studio, a desktop remote for Android TV and Google TV over Wi-Fi" width="100%">
</h1>

<p align="center">
  <a href="https://github.com/rubenthampy890-del/tv-studio/actions/workflows/ci.yml"><img src="https://github.com/rubenthampy890-del/tv-studio/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="#get-started"><img src="https://img.shields.io/badge/v0.1.1-preview-2264cc" alt="v0.1.1 preview"></a>
  <a href="#development"><img src="https://img.shields.io/badge/Tauri_2-Rust_%2B_React_19-167585" alt="Tauri 2 with Rust and React 19"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MITNA--1.0-b42335" alt="MITNA-1.0 license"></a>
</p>

<p align="center">
  <a href="#get-started">Get started</a> ·
  <a href="#connect-your-tv">Connect your TV</a> ·
  <a href="#keyboard-remote">Keyboard remote</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="#development">Development</a>
</p>

**TV Studio** lets you control an Android TV or Google TV from your computer. Use the arrow keys to browse, type a search with your keyboard, or drag an APK into the window to install it. TV Studio uses Android Debug Bridge (ADB) for control and scrcpy for video.

| [Find and pair a TV](docs/screenshots/discovery.png) | [Browse the App Hub](docs/screenshots/apps.png) |
| :---: | :---: |
| [![Light theme showing Wi-Fi discovery and manual connection](docs/screenshots/discovery.png)](docs/screenshots/discovery.png) | [![Dark theme showing the app catalog and APK controls](docs/screenshots/apps.png)](docs/screenshots/apps.png) |

*Screenshots show the desktop interface with sample devices. Select either image to enlarge it.*

## Get started

**Version 0.1.1 is a preview.** The desktop tests cover startup, IP-only connections, the authorization prompt, code pairing, and recovery from a stalled command. Discovery and playback tests used simulated TVs. Physical TV compatibility is still unverified.

[Download TV Studio for macOS, Windows, or Linux](https://github.com/rubenthampy890-del/tv-studio/releases) and choose the file for your computer. Each installer includes ADB and scrcpy-server. You can open the installed app without a terminal.

| Computer | Download |
| --- | --- |
| Mac with Apple Silicon | `aarch64.dmg` |
| Mac with Intel | `x64.dmg` |
| Windows x64 | `setup.exe` or `.msi` |
| Linux x64 | `.AppImage`, `.deb`, or `.rpm` |

<details>
<summary><strong>Build the standalone Mac app from source</strong></summary>

Install Git, Node.js 22, stable Rust, and the [Tauri prerequisites for macOS](https://v2.tauri.app/start/prerequisites/). Then run the following in Terminal.

```sh
git clone https://github.com/rubenthampy890-del/tv-studio.git
cd tv-studio
npm ci
npm run build:mac
open "src-tauri/target/release/bundle/macos"
```

Drag **TV Studio.app** into **Applications** and launch it from Finder. The bundle includes ADB, scrcpy-server, and the app and package catalogs. You can close Terminal after the build.

</details>

<details>
<summary><strong>Installing a packaged build on macOS, Windows, or Linux</strong></summary>

Check [Releases](https://github.com/rubenthampy890-del/tv-studio/releases) for available files. If your platform has no installer yet, follow the [development instructions](#development). Only install builds from a source you trust.

| Platform | Installation |
| --- | --- |
| macOS | Choose the Apple Silicon or Intel DMG and drag TV Studio into Applications. For an unsigned build, review [Apple’s per-app approval steps](https://support.apple.com/en-us/102445). |
| Windows x64 | Run the setup EXE or MSI. WebView2 may require internet access during setup. Verify the publisher if [SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation) displays a warning. Limit firewall access to trusted private networks. |
| Linux x64 | Make the AppImage executable with `chmod +x ./TV-Studio.AppImage` and launch it. For a DEB or RPM, use `sudo apt install ./package.deb` or `sudo dnf install ./package.rpm`. Substitute the downloaded filename. |

</details>

## Connect your TV

1. Connect the computer and TV to the same trusted network. Allow **Local Network** access if macOS asks.
2. Enable **Developer options** on the TV. On many models, select **Settings → System → About → Android TV OS build** seven times.
3. Enable network debugging. Select **Connect** beside the TV or enter its IP address and click **Connect**. TV Studio uses port 5555 by default.
4. If the TV shows **Allow USB debugging?**, select **Allow**. TV Studio waits for approval. On your own computer you can select **Always allow** to remember it.

On startup, TV Studio tries to reconnect to the most recently used saved TV when its address and port appear on the network.

### TVs with Wireless debugging

On the TV, open **Wireless debugging → Pair device with pairing code**. In TV Studio, open **Advanced → Pair with code** and enter the address, temporary pairing port and six digits shown on the TV. After pairing, use the connection port on the main Wireless debugging screen. For an already paired TV, paste its current `IP:port` and click **Connect**.

> [!TIP]
> **Pairing and connecting use different ports.** If pairing succeeds but the connection fails, retry with the port on the main Wireless debugging screen. You can keep the existing pairing.

## Keyboard remote

Open **Live Screen** and click outside any text field. You can also use the on-screen remote or send text from the remote drawer.

| Action | Keys | Action | Keys |
| --- | --- | --- | --- |
| Navigate | <kbd>←</kbd> <kbd>↑</kbd> <kbd>↓</kbd> <kbd>→</kbd> | Select | <kbd>Enter</kbd> |
| Back | <kbd>Esc</kbd> | Home | <kbd>Home</kbd> |
| Play or pause | <kbd>Space</kbd> | Mute | <kbd>M</kbd> |
| Volume down | <kbd>[</kbd> | Volume up | <kbd>]</kbd> |

### More tools

- **Live Screen** streams H.264 video, captures screenshots, and switches to PNG snapshots if the first video frame never arrives.
- **System & Info** shows device details, memory, and storage while you troubleshoot.
- **Apps & Sideload** lets you check upstream releases, inspect installed apps, and install local APKs.
- **Debloat** records package states before changes so you can review and restore them later.
- **Customize** lets you change the launcher and send wallpaper to the TV.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| No TVs appear | Keep the TV’s pairing dialog open and select **Scan Again**. Check for guest Wi-Fi isolation. On Mac, check **System Settings → Privacy & Security → Local Network**. Try the address manually. |
| Connection refused | Read the current address and port from the TV. Ports can change after a restart. Use `5555` only when the TV offers legacy network debugging on that port. |
| Waiting for authorization | Look for a confirmation prompt on the TV and verify the computer before approving it. |
| Blank preview | Try **PNG** mode and check the TV home screen. Protected video may appear black even when the connection is working. |
| No debugging option | Check the manufacturer’s instructions for your model and the [Android ADB guide](https://developer.android.com/tools/adb). |

> [!WARNING]
> Use ADB only with devices you control. Disable network debugging when finished and keep its ports off the public internet. Review APK sources, keep the original launcher installed, and check screenshots and diagnostics before sharing. Package backups cannot recover personal data or restore a lost ADB connection.

## Development

Install Node.js 22, stable Rust, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform. Run these commands from the repository root.

```sh
npm ci
node scripts/fetch-sidecars.mjs
npm run tauri dev
```

Keep ADB on your `PATH` for development builds without bundled tools. Use `npm run dev` for a browser-only preview with device access disabled.

<details>
<summary><strong>Run the checks locally</strong></summary>

```sh
npm run build
node scripts/fetch-sidecars.mjs --target all --dry-run
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

The Unix integration test exercises a simulated ADB process and a loopback scrcpy 5.1 stream. On Windows and Linux a desktop test launches the native window, opens and closes the pairing form, and checks recovery from a stalled subprocess. It uses simulated discovery responses. The [CI workflow](.github/workflows/ci.yml) runs Rust checks on macOS, Windows, and Linux. The [release workflow](.github/workflows/release.yml) defines platform-specific installer builds.

</details>

[IPC and video frames](docs/IPC_CONTRACT.md)

## License

TV Studio uses the [MIT + NO ANTHROPIC License (MITNA-1.0)](LICENSE). Section 2 excludes Anthropic and related parties. It also prohibits processing the project through Claude, Claude Code, or other tools that send it to Anthropic models.

Bundled tools such as ADB and scrcpy retain their [own licenses](THIRD_PARTY_NOTICES.md).
