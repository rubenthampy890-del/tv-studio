# Third-Party Notices

TV Studio incorporates or optionally bundles the following third-party software components in release builds. Raw binaries are **not** committed to this repository; they are fetched at build time by `scripts/fetch-sidecars.mjs`.

---

## Bundled Runtime Sidecars & Resources

### 1. Android SDK Platform-Tools (`adb`, `AdbWinApi.dll`, `AdbWinUsbApi.dll`)

- **Component:** Android Debug Bridge (`adb`) and Windows USB support DLLs (`AdbWinApi.dll`, `AdbWinUsbApi.dll`)
- **Copyright:** Google LLC / The Android Open Source Project
- **Official Source:** https://developer.android.com/tools/releases/platform-tools
- **Download Mirrors (used by `scripts/fetch-sidecars.mjs`):**
  - macOS: `https://dl.google.com/android/repository/platform-tools-latest-darwin.zip`
  - Windows: `https://dl.google.com/android/repository/platform-tools-latest-windows.zip`
  - Linux (x86_64 only): `https://dl.google.com/android/repository/platform-tools-latest-linux.zip` (Google does not publish ARM64 Linux prebuilts; ARM64 Linux uses system `adb` from PATH.)
- **License:** Android Software Development Kit License Agreement (for prebuilt Google-distributed SDK Platform-Tools binaries) and Apache License 2.0 (for underlying AOSP `adb` source code).
  - SDK Terms: https://developer.android.com/studio/terms
  - AOSP Licenses: https://source.android.com/docs/setup/about/licenses
- **Usage in TV Studio:** Executed as an unmodified subprocess sidecar to communicate with user-authorized Android TV / Google TV devices over Wi-Fi.

> **Maintainer Note:** Before distributing commercial or signed binaries, review the Android SDK License Terms regarding redistribution of prebuilt Platform-Tools binaries (or build `adb` from AOSP sources under Apache-2.0 if preferred).

---

### 2. scrcpy-server (`Genymobile/scrcpy`)

- **Component:** `scrcpy-server` (pinned in `scripts/fetch-sidecars.mjs`, default `v5.1`, saved as `src-tauri/resources/scrcpy-server.jar`)
- **Copyright:** © Genymobile and scrcpy contributors
- **Official Source:** https://github.com/Genymobile/scrcpy
- **License:** Apache License 2.0
  - Full text: https://github.com/Genymobile/scrcpy/blob/master/LICENSE
  - Apache 2.0 standard text: https://www.apache.org/licenses/LICENSE-2.0
- **Usage in TV Studio:** Pushed transiently over ADB to the connected TV device to provide low-latency live screen preview (Milestone 2+).

---

## Curated App Hub Entries (Not Bundled)

Apps listed in `resources/catalogs/apps.json` are **not** bundled with or redistributed by TV Studio. When a user chooses to install an app, TV Studio fetches information or assets directly from the upstream project's official distribution channel. Each app remains subject to its own license and terms.

---

## Dependency license inventory

The tables list package-declared licenses for all versions in both lockfiles, including development, optional and platform-specific dependencies. Each link points to the corresponding registry version. Check the license texts and required notices for the components shipped in a specific build before distribution.

### Rust crates (498)

| Package | Version | License |
| --- | --- | --- |
| [adler2](https://crates.io/crates/adler2/2.0.1) | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| [aho-corasick](https://crates.io/crates/aho-corasick/1.1.5) | 1.1.5 | Unlicense OR MIT |
| [alloc-no-stdlib](https://crates.io/crates/alloc-no-stdlib/3.0.0) | 3.0.0 | BSD-3-Clause |
| [alloc-stdlib](https://crates.io/crates/alloc-stdlib/0.3.0) | 0.3.0 | BSD-3-Clause |
| [android_system_properties](https://crates.io/crates/android_system_properties/0.1.7) | 0.1.7 | MIT OR Apache-2.0 |
| [anyhow](https://crates.io/crates/anyhow/1.0.105) | 1.0.105 | MIT OR Apache-2.0 |
| [arbitrary](https://crates.io/crates/arbitrary/1.5.0) | 1.5.0 | MIT OR Apache-2.0 |
| [async-broadcast](https://crates.io/crates/async-broadcast/0.7.2) | 0.7.2 | MIT OR Apache-2.0 |
| [async-channel](https://crates.io/crates/async-channel/2.5.0) | 2.5.0 | Apache-2.0 OR MIT |
| [async-executor](https://crates.io/crates/async-executor/1.14.1) | 1.14.1 | Apache-2.0 OR MIT |
| [async-io](https://crates.io/crates/async-io/2.7.0) | 2.7.0 | Apache-2.0 OR MIT |
| [async-lock](https://crates.io/crates/async-lock/3.5.0) | 3.5.0 | Apache-2.0 OR MIT |
| [async-process](https://crates.io/crates/async-process/2.6.0) | 2.6.0 | Apache-2.0 OR MIT |
| [async-recursion](https://crates.io/crates/async-recursion/1.2.0) | 1.2.0 | MIT OR Apache-2.0 |
| [async-signal](https://crates.io/crates/async-signal/0.2.15) | 0.2.15 | Apache-2.0 OR MIT |
| [async-task](https://crates.io/crates/async-task/4.8.0) | 4.8.0 | Apache-2.0 OR MIT |
| [async-trait](https://crates.io/crates/async-trait/0.1.92) | 0.1.92 | MIT OR Apache-2.0 |
| [atk](https://crates.io/crates/atk/0.19.0) | 0.19.0 | MIT |
| [atk-sys](https://crates.io/crates/atk-sys/0.19.0) | 0.19.0 | MIT |
| [atomic-waker](https://crates.io/crates/atomic-waker/1.1.2) | 1.1.2 | Apache-2.0 OR MIT |
| [autocfg](https://crates.io/crates/autocfg/1.5.2) | 1.5.2 | Apache-2.0 OR MIT |
| [base64](https://crates.io/crates/base64/0.21.7) | 0.21.7 | MIT OR Apache-2.0 |
| [base64](https://crates.io/crates/base64/0.22.1) | 0.22.1 | MIT OR Apache-2.0 |
| [base64](https://crates.io/crates/base64/0.23.1) | 0.23.1 | MIT OR Apache-2.0 |
| [bit-set](https://crates.io/crates/bit-set/0.11.1) | 0.11.1 | Apache-2.0 OR MIT |
| [bit-vec](https://crates.io/crates/bit-vec/0.10.2) | 0.10.2 | Apache-2.0 OR MIT |
| [bitflags](https://crates.io/crates/bitflags/2.13.2) | 2.13.2 | MIT OR Apache-2.0 |
| [block-buffer](https://crates.io/crates/block-buffer/0.10.4) | 0.10.4 | MIT OR Apache-2.0 |
| [block-buffer](https://crates.io/crates/block-buffer/0.12.3) | 0.12.3 | MIT OR Apache-2.0 |
| [block2](https://crates.io/crates/block2/0.6.2) | 0.6.2 | MIT |
| [blocking](https://crates.io/crates/blocking/1.7.0) | 1.7.0 | Apache-2.0 OR MIT |
| [brotli](https://crates.io/crates/brotli/9.1.6) | 9.1.6 | BSD-3-Clause AND MIT |
| [brotli-decompressor](https://crates.io/crates/brotli-decompressor/6.4.2) | 6.4.2 | BSD-3-Clause/MIT |
| [bumpalo](https://crates.io/crates/bumpalo/3.20.4) | 3.20.4 | MIT OR Apache-2.0 |
| [bytemuck](https://crates.io/crates/bytemuck/1.25.2) | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| [byteorder](https://crates.io/crates/byteorder/1.5.1) | 1.5.1 | Unlicense OR MIT |
| [byteorder-lite](https://crates.io/crates/byteorder-lite/0.1.0) | 0.1.0 | Unlicense OR MIT |
| [bytes](https://crates.io/crates/bytes/1.12.2) | 1.12.2 | MIT |
| [cairo-rs](https://crates.io/crates/cairo-rs/0.22.11) | 0.22.11 | MIT |
| [cairo-sys-rs](https://crates.io/crates/cairo-sys-rs/0.22.9) | 0.22.9 | MIT |
| [camino](https://crates.io/crates/camino/1.2.6) | 1.2.6 | MIT OR Apache-2.0 |
| [cargo-platform](https://crates.io/crates/cargo-platform/0.3.3) | 0.3.3 | MIT OR Apache-2.0 |
| [cargo_metadata](https://crates.io/crates/cargo_metadata/0.23.1) | 0.23.1 | MIT |
| [cargo_toml](https://crates.io/crates/cargo_toml/1.0.1) | 1.0.1 | Apache-2.0 OR MIT |
| [cc](https://crates.io/crates/cc/1.15.0) | 1.15.0 | MIT OR Apache-2.0 |
| [cesu8](https://crates.io/crates/cesu8/1.1.0) | 1.1.0 | Apache-2.0/MIT |
| [cfb](https://crates.io/crates/cfb/0.14.0) | 0.14.0 | MIT |
| [cfg-expr](https://crates.io/crates/cfg-expr/0.20.11) | 0.20.11 | MIT OR Apache-2.0 |
| [cfg-if](https://crates.io/crates/cfg-if/1.0.5) | 1.0.5 | MIT OR Apache-2.0 |
| [cfg_aliases](https://crates.io/crates/cfg_aliases/0.2.2) | 0.2.2 | MIT |
| [chacha20](https://crates.io/crates/chacha20/0.10.2) | 0.10.2 | MIT OR Apache-2.0 |
| [chrono](https://crates.io/crates/chrono/0.4.46) | 0.4.46 | MIT OR Apache-2.0 |
| [combine](https://crates.io/crates/combine/4.6.10) | 4.6.10 | MIT |
| [concurrent-queue](https://crates.io/crates/concurrent-queue/2.5.0) | 2.5.0 | Apache-2.0 OR MIT |
| [const-oid](https://crates.io/crates/const-oid/0.10.3) | 0.10.3 | Apache-2.0 OR MIT |
| [cookie](https://crates.io/crates/cookie/0.18.4) | 0.18.4 | MIT OR Apache-2.0 |
| [core-foundation](https://crates.io/crates/core-foundation/0.10.1) | 0.10.1 | MIT OR Apache-2.0 |
| [core-foundation-sys](https://crates.io/crates/core-foundation-sys/0.8.7) | 0.8.7 | MIT OR Apache-2.0 |
| [core-graphics](https://crates.io/crates/core-graphics/0.25.0) | 0.25.0 | MIT OR Apache-2.0 |
| [core-graphics-types](https://crates.io/crates/core-graphics-types/0.2.0) | 0.2.0 | MIT OR Apache-2.0 |
| [cpufeatures](https://crates.io/crates/cpufeatures/0.2.17) | 0.2.17 | MIT OR Apache-2.0 |
| [cpufeatures](https://crates.io/crates/cpufeatures/0.3.2) | 0.3.2 | MIT OR Apache-2.0 |
| [crc32fast](https://crates.io/crates/crc32fast/1.5.6) | 1.5.6 | MIT OR Apache-2.0 |
| [crossbeam-channel](https://crates.io/crates/crossbeam-channel/0.5.17) | 0.5.17 | MIT OR Apache-2.0 |
| [crossbeam-utils](https://crates.io/crates/crossbeam-utils/0.8.23) | 0.8.23 | MIT OR Apache-2.0 |
| [crypto-common](https://crates.io/crates/crypto-common/0.1.7) | 0.1.7 | MIT OR Apache-2.0 |
| [crypto-common](https://crates.io/crates/crypto-common/0.2.2) | 0.2.2 | MIT OR Apache-2.0 |
| [cssparser](https://crates.io/crates/cssparser/0.38.0) | 0.38.0 | MPL-2.0 |
| [cssparser-macros](https://crates.io/crates/cssparser-macros/0.7.1) | 0.7.1 | MPL-2.0 |
| [ctor](https://crates.io/crates/ctor/1.0.15) | 1.0.15 | Apache-2.0 OR MIT |
| [darling](https://crates.io/crates/darling/0.20.11) | 0.20.11 | MIT |
| [darling](https://crates.io/crates/darling/0.24.1) | 0.24.1 | MIT |
| [darling_core](https://crates.io/crates/darling_core/0.20.11) | 0.20.11 | MIT |
| [darling_core](https://crates.io/crates/darling_core/0.24.1) | 0.24.1 | MIT |
| [darling_macro](https://crates.io/crates/darling_macro/0.20.11) | 0.20.11 | MIT |
| [darling_macro](https://crates.io/crates/darling_macro/0.24.1) | 0.24.1 | MIT |
| [dbus](https://crates.io/crates/dbus/0.9.12) | 0.9.12 | Apache-2.0/MIT |
| [deranged](https://crates.io/crates/deranged/0.5.9) | 0.5.9 | MIT OR Apache-2.0 |
| [derive_arbitrary](https://crates.io/crates/derive_arbitrary/1.5.0) | 1.5.0 | MIT OR Apache-2.0 |
| [derive_builder](https://crates.io/crates/derive_builder/0.20.2) | 0.20.2 | MIT OR Apache-2.0 |
| [derive_builder_core](https://crates.io/crates/derive_builder_core/0.20.2) | 0.20.2 | MIT OR Apache-2.0 |
| [derive_builder_macro](https://crates.io/crates/derive_builder_macro/0.20.2) | 0.20.2 | MIT OR Apache-2.0 |
| [derive_more](https://crates.io/crates/derive_more/2.1.1) | 2.1.1 | MIT |
| [derive_more-impl](https://crates.io/crates/derive_more-impl/2.1.1) | 2.1.1 | MIT |
| [digest](https://crates.io/crates/digest/0.10.7) | 0.10.7 | MIT OR Apache-2.0 |
| [digest](https://crates.io/crates/digest/0.11.3) | 0.11.3 | MIT OR Apache-2.0 |
| [dirs](https://crates.io/crates/dirs/7.0.0) | 7.0.0 | MIT OR Apache-2.0 |
| [dirs-sys](https://crates.io/crates/dirs-sys/0.5.0) | 0.5.0 | MIT OR Apache-2.0 |
| [dispatch2](https://crates.io/crates/dispatch2/0.3.1) | 0.3.1 | Zlib OR Apache-2.0 OR MIT |
| [displaydoc](https://crates.io/crates/displaydoc/0.2.7) | 0.2.7 | MIT OR Apache-2.0 |
| [dlopen2](https://crates.io/crates/dlopen2/0.8.2) | 0.8.2 | MIT |
| [dlopen2_derive](https://crates.io/crates/dlopen2_derive/0.4.3) | 0.4.3 | MIT |
| [dom_query](https://crates.io/crates/dom_query/0.30.0) | 0.30.0 | MIT |
| [dpi](https://crates.io/crates/dpi/0.1.2) | 0.1.2 | Apache-2.0 AND MIT |
| [dtoa](https://crates.io/crates/dtoa/1.0.11) | 1.0.11 | MIT OR Apache-2.0 |
| [dtoa-short](https://crates.io/crates/dtoa-short/0.3.5) | 0.3.5 | MPL-2.0 |
| [dunce](https://crates.io/crates/dunce/1.0.5) | 1.0.5 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| [dyn-clone](https://crates.io/crates/dyn-clone/1.0.20) | 1.0.20 | MIT OR Apache-2.0 |
| [either](https://crates.io/crates/either/1.19.0) | 1.19.0 | MIT OR Apache-2.0 |
| [embed-resource](https://crates.io/crates/embed-resource/3.0.12) | 3.0.12 | MIT |
| [embed_plist](https://crates.io/crates/embed_plist/1.2.2) | 1.2.2 | MIT OR Apache-2.0 |
| [endi](https://crates.io/crates/endi/1.1.1) | 1.1.1 | MIT |
| [enumflags2](https://crates.io/crates/enumflags2/0.7.12) | 0.7.12 | MIT OR Apache-2.0 |
| [enumflags2_derive](https://crates.io/crates/enumflags2_derive/0.7.12) | 0.7.12 | MIT OR Apache-2.0 |
| [equivalent](https://crates.io/crates/equivalent/1.0.3) | 1.0.3 | Apache-2.0 OR MIT |
| [erased-serde](https://crates.io/crates/erased-serde/0.4.12) | 0.4.12 | MIT OR Apache-2.0 |
| [errno](https://crates.io/crates/errno/0.3.15) | 0.3.15 | MIT OR Apache-2.0 |
| [event-listener](https://crates.io/crates/event-listener/5.4.2) | 5.4.2 | Apache-2.0 OR MIT |
| [event-listener-strategy](https://crates.io/crates/event-listener-strategy/0.5.4) | 0.5.4 | Apache-2.0 OR MIT |
| [fastrand](https://crates.io/crates/fastrand/2.5.0) | 2.5.0 | Apache-2.0 OR MIT |
| [fdeflate](https://crates.io/crates/fdeflate/0.3.7) | 0.3.7 | MIT OR Apache-2.0 |
| [field-offset](https://crates.io/crates/field-offset/0.3.7) | 0.3.7 | MIT OR Apache-2.0 |
| [find-msvc-tools](https://crates.io/crates/find-msvc-tools/0.1.18) | 0.1.18 | MIT OR Apache-2.0 |
| [flate2](https://crates.io/crates/flate2/1.1.11) | 1.1.11 | MIT OR Apache-2.0 |
| [flume](https://crates.io/crates/flume/0.11.1) | 0.11.1 | Apache-2.0/MIT |
| [fnv](https://crates.io/crates/fnv/1.0.7) | 1.0.7 | Apache-2.0 / MIT |
| [foldhash](https://crates.io/crates/foldhash/0.2.0) | 0.2.0 | Zlib |
| [foreign-types](https://crates.io/crates/foreign-types/0.5.0) | 0.5.0 | MIT/Apache-2.0 |
| [foreign-types-macros](https://crates.io/crates/foreign-types-macros/0.2.4) | 0.2.4 | MIT/Apache-2.0 |
| [foreign-types-shared](https://crates.io/crates/foreign-types-shared/0.3.1) | 0.3.1 | MIT/Apache-2.0 |
| [form_urlencoded](https://crates.io/crates/form_urlencoded/1.2.3) | 1.2.3 | MIT OR Apache-2.0 |
| [futures-channel](https://crates.io/crates/futures-channel/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-core](https://crates.io/crates/futures-core/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-executor](https://crates.io/crates/futures-executor/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-io](https://crates.io/crates/futures-io/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-lite](https://crates.io/crates/futures-lite/2.7.0) | 2.7.0 | Apache-2.0 OR MIT |
| [futures-macro](https://crates.io/crates/futures-macro/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-sink](https://crates.io/crates/futures-sink/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-task](https://crates.io/crates/futures-task/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-util](https://crates.io/crates/futures-util/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [gdk](https://crates.io/crates/gdk/0.19.0) | 0.19.0 | MIT |
| [gdk-pixbuf](https://crates.io/crates/gdk-pixbuf/0.22.11) | 0.22.11 | MIT |
| [gdk-pixbuf-sys](https://crates.io/crates/gdk-pixbuf-sys/0.22.9) | 0.22.9 | MIT |
| [gdk-sys](https://crates.io/crates/gdk-sys/0.19.0) | 0.19.0 | MIT |
| [gdkwayland-sys](https://crates.io/crates/gdkwayland-sys/0.19.0) | 0.19.0 | MIT |
| [gdkx11](https://crates.io/crates/gdkx11/0.19.0) | 0.19.0 | MIT |
| [gdkx11-sys](https://crates.io/crates/gdkx11-sys/0.19.0) | 0.19.0 | MIT |
| [generic-array](https://crates.io/crates/generic-array/0.14.7) | 0.14.7 | MIT |
| [getrandom](https://crates.io/crates/getrandom/0.2.17) | 0.2.17 | MIT OR Apache-2.0 |
| [getrandom](https://crates.io/crates/getrandom/0.3.4) | 0.3.4 | MIT OR Apache-2.0 |
| [getrandom](https://crates.io/crates/getrandom/0.4.4) | 0.4.4 | MIT OR Apache-2.0 |
| [getset](https://crates.io/crates/getset/0.1.8) | 0.1.8 | MIT |
| [gio](https://crates.io/crates/gio/0.22.11) | 0.22.11 | MIT |
| [gio-sys](https://crates.io/crates/gio-sys/0.22.11) | 0.22.11 | MIT |
| [glib](https://crates.io/crates/glib/0.22.11) | 0.22.11 | MIT |
| [glib-macros](https://crates.io/crates/glib-macros/0.22.11) | 0.22.11 | MIT |
| [glib-sys](https://crates.io/crates/glib-sys/0.22.11) | 0.22.11 | MIT |
| [glob](https://crates.io/crates/glob/0.3.4) | 0.3.4 | MIT OR Apache-2.0 |
| [gobject-sys](https://crates.io/crates/gobject-sys/0.22.9) | 0.22.9 | MIT |
| [gtk](https://crates.io/crates/gtk/0.19.0) | 0.19.0 | MIT |
| [gtk-sys](https://crates.io/crates/gtk-sys/0.19.0) | 0.19.0 | MIT |
| [gtk3-macros](https://crates.io/crates/gtk3-macros/0.19.0) | 0.19.0 | MIT |
| [hashbrown](https://crates.io/crates/hashbrown/0.12.3) | 0.12.3 | MIT OR Apache-2.0 |
| [hashbrown](https://crates.io/crates/hashbrown/0.17.2) | 0.17.2 | MIT OR Apache-2.0 |
| [heck](https://crates.io/crates/heck/0.5.0) | 0.5.0 | MIT OR Apache-2.0 |
| [hermit-abi](https://crates.io/crates/hermit-abi/0.5.3) | 0.5.3 | MIT OR Apache-2.0 |
| [hex](https://crates.io/crates/hex/0.4.3) | 0.4.3 | MIT OR Apache-2.0 |
| [html5ever](https://crates.io/crates/html5ever/0.40.1) | 0.40.1 | MIT OR Apache-2.0 |
| [http](https://crates.io/crates/http/1.6.0) | 1.6.0 | MIT OR Apache-2.0 |
| [http-body](https://crates.io/crates/http-body/1.1.0) | 1.1.0 | MIT |
| [http-body-util](https://crates.io/crates/http-body-util/0.1.5) | 0.1.5 | MIT |
| [httparse](https://crates.io/crates/httparse/1.10.1) | 1.10.1 | MIT OR Apache-2.0 |
| [hybrid-array](https://crates.io/crates/hybrid-array/0.4.16) | 0.4.16 | MIT OR Apache-2.0 |
| [hyper](https://crates.io/crates/hyper/1.13.1) | 1.13.1 | MIT |
| [hyper-rustls](https://crates.io/crates/hyper-rustls/0.27.11) | 0.27.11 | Apache-2.0 OR ISC OR MIT |
| [hyper-util](https://crates.io/crates/hyper-util/0.1.22) | 0.1.22 | MIT |
| [iana-time-zone](https://crates.io/crates/iana-time-zone/0.1.65) | 0.1.65 | MIT OR Apache-2.0 |
| [iana-time-zone-haiku](https://crates.io/crates/iana-time-zone-haiku/0.1.2) | 0.1.2 | MIT OR Apache-2.0 |
| [ico](https://crates.io/crates/ico/0.6.0) | 0.6.0 | MIT |
| [icu_collections](https://crates.io/crates/icu_collections/2.4.0) | 2.4.0 | Unicode-3.0 |
| [icu_locale_core](https://crates.io/crates/icu_locale_core/2.4.0) | 2.4.0 | Unicode-3.0 |
| [icu_normalizer](https://crates.io/crates/icu_normalizer/2.4.0) | 2.4.0 | Unicode-3.0 |
| [icu_normalizer_data](https://crates.io/crates/icu_normalizer_data/2.4.0) | 2.4.0 | Unicode-3.0 |
| [icu_properties](https://crates.io/crates/icu_properties/2.4.0) | 2.4.0 | Unicode-3.0 |
| [icu_properties_data](https://crates.io/crates/icu_properties_data/2.4.0) | 2.4.0 | Unicode-3.0 |
| [icu_provider](https://crates.io/crates/icu_provider/2.4.0) | 2.4.0 | Unicode-3.0 |
| [ident_case](https://crates.io/crates/ident_case/1.0.1) | 1.0.1 | MIT/Apache-2.0 |
| [idna](https://crates.io/crates/idna/1.1.0) | 1.1.0 | MIT OR Apache-2.0 |
| [idna_adapter](https://crates.io/crates/idna_adapter/1.2.2) | 1.2.2 | Apache-2.0 OR MIT |
| [if-addrs](https://crates.io/crates/if-addrs/0.13.4) | 0.13.4 | MIT OR BSD-3-Clause |
| [image](https://crates.io/crates/image/0.25.10) | 0.25.10 | MIT OR Apache-2.0 |
| [image-webp](https://crates.io/crates/image-webp/0.2.5) | 0.2.5 | MIT OR Apache-2.0 |
| [indexmap](https://crates.io/crates/indexmap/1.9.3) | 1.9.3 | Apache-2.0 OR MIT |
| [indexmap](https://crates.io/crates/indexmap/2.15.0) | 2.15.0 | Apache-2.0 OR MIT |
| [infer](https://crates.io/crates/infer/0.22.0) | 0.22.0 | MIT |
| [ipnet](https://crates.io/crates/ipnet/2.12.3) | 2.12.3 | MIT OR Apache-2.0 |
| [is-docker](https://crates.io/crates/is-docker/0.2.0) | 0.2.0 | MIT |
| [is-wsl](https://crates.io/crates/is-wsl/0.4.0) | 0.4.0 | MIT |
| [itoa](https://crates.io/crates/itoa/1.0.19) | 1.0.19 | MIT OR Apache-2.0 |
| [javascriptcore-rs](https://crates.io/crates/javascriptcore-rs/2.1.0) | 2.1.0 | MIT |
| [javascriptcore-rs-sys](https://crates.io/crates/javascriptcore-rs-sys/2.1.0) | 2.1.0 | MIT |
| [jni](https://crates.io/crates/jni/0.21.1) | 0.21.1 | MIT/Apache-2.0 |
| [jni-sys](https://crates.io/crates/jni-sys/0.3.1) | 0.3.1 | MIT OR Apache-2.0 |
| [jni-sys](https://crates.io/crates/jni-sys/0.4.1) | 0.4.1 | MIT OR Apache-2.0 |
| [jni-sys-macros](https://crates.io/crates/jni-sys-macros/0.4.1) | 0.4.1 | MIT OR Apache-2.0 |
| [js-sys](https://crates.io/crates/js-sys/0.3.107) | 0.3.107 | MIT OR Apache-2.0 |
| [json-patch](https://crates.io/crates/json-patch/5.0.0) | 5.0.0 | MIT/Apache-2.0 |
| [jsonptr](https://crates.io/crates/jsonptr/0.8.2) | 0.8.2 | MIT OR Apache-2.0 |
| [keyboard-types](https://crates.io/crates/keyboard-types/0.8.3) | 0.8.3 | MIT OR Apache-2.0 |
| [libappindicator](https://crates.io/crates/libappindicator/0.10.0) | 0.10.0 | Apache-2.0 OR MIT |
| [libappindicator-sys](https://crates.io/crates/libappindicator-sys/0.10.0) | 0.10.0 | Apache-2.0 OR MIT |
| [libc](https://crates.io/crates/libc/0.2.192) | 0.2.192 | MIT OR Apache-2.0 |
| [libdbus-sys](https://crates.io/crates/libdbus-sys/0.2.7) | 0.2.7 | Apache-2.0/MIT |
| [libloading](https://crates.io/crates/libloading/0.9.1) | 0.9.1 | ISC |
| [libredox](https://crates.io/crates/libredox/0.1.25) | 0.1.25 | MIT |
| [link-section](https://crates.io/crates/link-section/0.19.5) | 0.19.5 | Apache-2.0 OR MIT |
| [linux-raw-sys](https://crates.io/crates/linux-raw-sys/0.12.1) | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [litemap](https://crates.io/crates/litemap/0.8.3) | 0.8.3 | Unicode-3.0 |
| [local-ip-address](https://crates.io/crates/local-ip-address/0.6.15) | 0.6.15 | MIT OR Apache-2.0 |
| [lock_api](https://crates.io/crates/lock_api/0.4.14) | 0.4.14 | MIT OR Apache-2.0 |
| [log](https://crates.io/crates/log/0.4.35) | 0.4.35 | MIT OR Apache-2.0 |
| [lru-slab](https://crates.io/crates/lru-slab/0.1.3) | 0.1.3 | MIT OR Apache-2.0 OR Zlib |
| [markup5ever](https://crates.io/crates/markup5ever/0.40.0) | 0.40.0 | MIT OR Apache-2.0 |
| [mdns-sd](https://crates.io/crates/mdns-sd/0.13.11) | 0.13.11 | Apache-2.0 OR MIT |
| [memchr](https://crates.io/crates/memchr/2.8.4) | 2.8.4 | Unlicense OR MIT |
| [memoffset](https://crates.io/crates/memoffset/0.9.1) | 0.9.1 | MIT |
| [mime](https://crates.io/crates/mime/0.3.18) | 0.3.18 | MIT OR Apache-2.0 |
| [miniz_oxide](https://crates.io/crates/miniz_oxide/0.8.9) | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| [miniz_oxide](https://crates.io/crates/miniz_oxide/0.9.1) | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| [mio](https://crates.io/crates/mio/1.2.6) | 1.2.6 | MIT |
| [moxcms](https://crates.io/crates/moxcms/0.8.2) | 0.8.2 | BSD-3-Clause OR Apache-2.0 |
| [muda](https://crates.io/crates/muda/0.22.3) | 0.22.3 | Apache-2.0 OR MIT |
| [ndk](https://crates.io/crates/ndk/0.9.0) | 0.9.0 | MIT OR Apache-2.0 |
| [ndk-context](https://crates.io/crates/ndk-context/0.1.1) | 0.1.1 | MIT OR Apache-2.0 |
| [ndk-sys](https://crates.io/crates/ndk-sys/0.6.0+11769913) | 0.6.0+11769913 | MIT OR Apache-2.0 |
| [neli](https://crates.io/crates/neli/0.7.5) | 0.7.5 | BSD-3-Clause |
| [neli-proc-macros](https://crates.io/crates/neli-proc-macros/0.2.2) | 0.2.2 | BSD-3-Clause |
| [new_debug_unreachable](https://crates.io/crates/new_debug_unreachable/1.0.6) | 1.0.6 | MIT |
| [num-conv](https://crates.io/crates/num-conv/0.2.2) | 0.2.2 | MIT OR Apache-2.0 |
| [num-traits](https://crates.io/crates/num-traits/0.2.19) | 0.2.19 | MIT OR Apache-2.0 |
| [num_enum](https://crates.io/crates/num_enum/0.7.6) | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 |
| [num_enum_derive](https://crates.io/crates/num_enum_derive/0.7.6) | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 |
| [objc2](https://crates.io/crates/objc2/0.6.5) | 0.6.5 | MIT |
| [objc2-app-kit](https://crates.io/crates/objc2-app-kit/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-cloud-kit](https://crates.io/crates/objc2-cloud-kit/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-core-data](https://crates.io/crates/objc2-core-data/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-core-foundation](https://crates.io/crates/objc2-core-foundation/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-core-graphics](https://crates.io/crates/objc2-core-graphics/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-core-image](https://crates.io/crates/objc2-core-image/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-core-location](https://crates.io/crates/objc2-core-location/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-core-text](https://crates.io/crates/objc2-core-text/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-encode](https://crates.io/crates/objc2-encode/4.1.0) | 4.1.0 | MIT |
| [objc2-exception-helper](https://crates.io/crates/objc2-exception-helper/0.1.1) | 0.1.1 | Zlib OR Apache-2.0 OR MIT |
| [objc2-foundation](https://crates.io/crates/objc2-foundation/0.3.2) | 0.3.2 | MIT |
| [objc2-io-surface](https://crates.io/crates/objc2-io-surface/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-quartz-core](https://crates.io/crates/objc2-quartz-core/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-ui-kit](https://crates.io/crates/objc2-ui-kit/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-uniform-type-identifiers](https://crates.io/crates/objc2-uniform-type-identifiers/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-user-notifications](https://crates.io/crates/objc2-user-notifications/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [objc2-web-kit](https://crates.io/crates/objc2-web-kit/0.3.2) | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| [once_cell](https://crates.io/crates/once_cell/1.21.4) | 1.21.4 | MIT OR Apache-2.0 |
| [open](https://crates.io/crates/open/5.4.5) | 5.4.5 | MIT |
| [option-ext](https://crates.io/crates/option-ext/0.2.0) | 0.2.0 | MPL-2.0 |
| [ordered-stream](https://crates.io/crates/ordered-stream/0.2.0) | 0.2.0 | MIT OR Apache-2.0 |
| [pango](https://crates.io/crates/pango/0.22.9) | 0.22.9 | MIT |
| [pango-sys](https://crates.io/crates/pango-sys/0.22.11) | 0.22.11 | MIT |
| [parking](https://crates.io/crates/parking/2.2.1) | 2.2.1 | Apache-2.0 OR MIT |
| [parking_lot](https://crates.io/crates/parking_lot/0.12.5) | 0.12.5 | MIT OR Apache-2.0 |
| [parking_lot_core](https://crates.io/crates/parking_lot_core/0.9.12) | 0.9.12 | MIT OR Apache-2.0 |
| [percent-encoding](https://crates.io/crates/percent-encoding/2.3.2) | 2.3.2 | MIT OR Apache-2.0 |
| [phf](https://crates.io/crates/phf/0.14.0) | 0.14.0 | MIT |
| [phf_codegen](https://crates.io/crates/phf_codegen/0.14.0) | 0.14.0 | MIT |
| [phf_generator](https://crates.io/crates/phf_generator/0.14.0) | 0.14.0 | MIT |
| [phf_macros](https://crates.io/crates/phf_macros/0.14.0) | 0.14.0 | MIT |
| [phf_shared](https://crates.io/crates/phf_shared/0.14.0) | 0.14.0 | MIT |
| [pin-project-lite](https://crates.io/crates/pin-project-lite/0.2.19) | 0.2.19 | Apache-2.0 OR MIT |
| [piper](https://crates.io/crates/piper/0.2.5) | 0.2.5 | MIT OR Apache-2.0 |
| [pkg-config](https://crates.io/crates/pkg-config/0.3.34) | 0.3.34 | MIT OR Apache-2.0 |
| [plist](https://crates.io/crates/plist/1.10.5) | 1.10.5 | MIT |
| [png](https://crates.io/crates/png/0.18.1) | 0.18.1 | MIT OR Apache-2.0 |
| [polling](https://crates.io/crates/polling/3.12.0) | 3.12.0 | Apache-2.0 OR MIT |
| [potential_utf](https://crates.io/crates/potential_utf/0.1.6) | 0.1.6 | Unicode-3.0 |
| [powerfmt](https://crates.io/crates/powerfmt/0.2.1) | 0.2.1 | MIT OR Apache-2.0 |
| [precomputed-hash](https://crates.io/crates/precomputed-hash/0.1.1) | 0.1.1 | MIT |
| [proc-macro-crate](https://crates.io/crates/proc-macro-crate/3.5.0) | 3.5.0 | MIT OR Apache-2.0 |
| [proc-macro2](https://crates.io/crates/proc-macro2/1.0.107) | 1.0.107 | MIT OR Apache-2.0 |
| [pxfm](https://crates.io/crates/pxfm/0.2.2) | 0.2.2 | BSD-3-Clause OR Apache-2.0 |
| [quick-error](https://crates.io/crates/quick-error/2.0.1) | 2.0.1 | MIT/Apache-2.0 |
| [quick-xml](https://crates.io/crates/quick-xml/0.42.0) | 0.42.0 | MIT |
| [quinn](https://crates.io/crates/quinn/0.11.12) | 0.11.12 | MIT OR Apache-2.0 |
| [quinn-proto](https://crates.io/crates/quinn-proto/0.11.19) | 0.11.19 | MIT OR Apache-2.0 |
| [quinn-udp](https://crates.io/crates/quinn-udp/0.5.16) | 0.5.16 | MIT OR Apache-2.0 |
| [quote](https://crates.io/crates/quote/1.0.47) | 1.0.47 | MIT OR Apache-2.0 |
| [r-efi](https://crates.io/crates/r-efi/5.3.0) | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| [r-efi](https://crates.io/crates/r-efi/7.2.0) | 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| [rand](https://crates.io/crates/rand/0.10.5) | 0.10.5 | MIT OR Apache-2.0 |
| [rand_core](https://crates.io/crates/rand_core/0.10.1) | 0.10.1 | MIT OR Apache-2.0 |
| [rand_pcg](https://crates.io/crates/rand_pcg/0.10.3) | 0.10.3 | MIT OR Apache-2.0 |
| [raw-window-handle](https://crates.io/crates/raw-window-handle/0.6.2) | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| [redox_syscall](https://crates.io/crates/redox_syscall/0.5.18) | 0.5.18 | MIT |
| [redox_users](https://crates.io/crates/redox_users/0.5.3) | 0.5.3 | MIT |
| [regex](https://crates.io/crates/regex/1.13.2) | 1.13.2 | MIT OR Apache-2.0 |
| [regex-automata](https://crates.io/crates/regex-automata/0.4.19) | 0.4.19 | MIT OR Apache-2.0 |
| [regex-syntax](https://crates.io/crates/regex-syntax/0.8.12) | 0.8.12 | MIT OR Apache-2.0 |
| [reqwest](https://crates.io/crates/reqwest/0.12.28) | 0.12.28 | MIT OR Apache-2.0 |
| [reqwest](https://crates.io/crates/reqwest/0.13.5) | 0.13.5 | MIT OR Apache-2.0 |
| [rfd](https://crates.io/crates/rfd/0.18.0) | 0.18.0 | MIT |
| [ring](https://crates.io/crates/ring/0.17.14) | 0.17.14 | Apache-2.0 AND ISC |
| [rustc-hash](https://crates.io/crates/rustc-hash/2.1.5) | 2.1.5 | Apache-2.0 OR MIT |
| [rustc_version](https://crates.io/crates/rustc_version/0.4.1) | 0.4.1 | MIT OR Apache-2.0 |
| [rustix](https://crates.io/crates/rustix/1.1.6) | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [rustls](https://crates.io/crates/rustls/0.23.49) | 0.23.49 | Apache-2.0 OR ISC OR MIT |
| [rustls-pki-types](https://crates.io/crates/rustls-pki-types/1.16.0) | 1.16.0 | MIT OR Apache-2.0 |
| [rustls-webpki](https://crates.io/crates/rustls-webpki/0.103.17) | 0.103.17 | ISC |
| [rustversion](https://crates.io/crates/rustversion/1.0.23) | 1.0.23 | MIT OR Apache-2.0 |
| [ryu](https://crates.io/crates/ryu/1.0.23) | 1.0.23 | Apache-2.0 OR BSL-1.0 |
| [same-file](https://crates.io/crates/same-file/1.0.6) | 1.0.6 | Unlicense/MIT |
| [schemars](https://crates.io/crates/schemars/0.8.22) | 0.8.22 | MIT |
| [schemars_derive](https://crates.io/crates/schemars_derive/0.8.22) | 0.8.22 | MIT |
| [scopeguard](https://crates.io/crates/scopeguard/1.2.0) | 1.2.0 | MIT OR Apache-2.0 |
| [selectors](https://crates.io/crates/selectors/0.41.0) | 0.41.0 | MPL-2.0 |
| [semver](https://crates.io/crates/semver/1.0.28) | 1.0.28 | MIT OR Apache-2.0 |
| [serde](https://crates.io/crates/serde/1.0.230) | 1.0.230 | MIT OR Apache-2.0 |
| [serde-untagged](https://crates.io/crates/serde-untagged/0.1.9) | 0.1.9 | MIT OR Apache-2.0 |
| [serde_core](https://crates.io/crates/serde_core/1.0.230) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_derive](https://crates.io/crates/serde_derive/1.0.230) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_derive_internals](https://crates.io/crates/serde_derive_internals/0.29.1) | 0.29.1 | MIT OR Apache-2.0 |
| [serde_json](https://crates.io/crates/serde_json/1.0.157) | 1.0.157 | MIT OR Apache-2.0 |
| [serde_repr](https://crates.io/crates/serde_repr/0.1.21) | 0.1.21 | MIT OR Apache-2.0 |
| [serde_spanned](https://crates.io/crates/serde_spanned/1.1.3) | 1.1.3 | MIT OR Apache-2.0 |
| [serde_urlencoded](https://crates.io/crates/serde_urlencoded/0.7.1) | 0.7.1 | MIT/Apache-2.0 |
| [serde_with](https://crates.io/crates/serde_with/3.25.0) | 3.25.0 | MIT OR Apache-2.0 |
| [serde_with_macros](https://crates.io/crates/serde_with_macros/3.25.0) | 3.25.0 | MIT OR Apache-2.0 |
| [serialize-to-javascript](https://crates.io/crates/serialize-to-javascript/0.1.2) | 0.1.2 | MIT OR Apache-2.0 |
| [serialize-to-javascript-impl](https://crates.io/crates/serialize-to-javascript-impl/0.1.2) | 0.1.2 | MIT OR Apache-2.0 |
| [servo_arc](https://crates.io/crates/servo_arc/0.5.0) | 0.5.0 | MIT OR Apache-2.0 |
| [sha2](https://crates.io/crates/sha2/0.10.9) | 0.10.9 | MIT OR Apache-2.0 |
| [sha2](https://crates.io/crates/sha2/0.11.3) | 0.11.3 | MIT OR Apache-2.0 |
| [shlex](https://crates.io/crates/shlex/2.0.1) | 2.0.1 | MIT OR Apache-2.0 |
| [signal-hook-registry](https://crates.io/crates/signal-hook-registry/1.4.9) | 1.4.9 | MIT OR Apache-2.0 |
| [simd-adler32](https://crates.io/crates/simd-adler32/0.3.10) | 0.3.10 | MIT |
| [siphasher](https://crates.io/crates/siphasher/1.0.5) | 1.0.5 | MIT OR Apache-2.0 |
| [slab](https://crates.io/crates/slab/0.4.12) | 0.4.12 | MIT |
| [smallvec](https://crates.io/crates/smallvec/1.16.7) | 1.16.7 | MIT OR Apache-2.0 |
| [socket2](https://crates.io/crates/socket2/0.5.10) | 0.5.10 | MIT OR Apache-2.0 |
| [socket2](https://crates.io/crates/socket2/0.6.7) | 0.6.7 | MIT OR Apache-2.0 |
| [soup3](https://crates.io/crates/soup3/0.9.0) | 0.9.0 | MIT |
| [soup3-sys](https://crates.io/crates/soup3-sys/0.9.0) | 0.9.0 | MIT |
| [spin](https://crates.io/crates/spin/0.9.9) | 0.9.9 | MIT |
| [stable_deref_trait](https://crates.io/crates/stable_deref_trait/1.2.1) | 1.2.1 | MIT OR Apache-2.0 |
| [static_vcruntime](https://crates.io/crates/static_vcruntime/3.0.0) | 3.0.0 | MIT OR Apache-2.0 OR Zlib |
| [string_cache](https://crates.io/crates/string_cache/0.11.0) | 0.11.0 | MIT OR Apache-2.0 |
| [string_cache_codegen](https://crates.io/crates/string_cache_codegen/0.11.2) | 0.11.2 | MIT OR Apache-2.0 |
| [strsim](https://crates.io/crates/strsim/0.11.1) | 0.11.1 | MIT |
| [subtle](https://crates.io/crates/subtle/2.6.1) | 2.6.1 | BSD-3-Clause |
| [swift-rs](https://crates.io/crates/swift-rs/1.0.9) | 1.0.9 | MIT OR Apache-2.0 |
| [syn](https://crates.io/crates/syn/2.0.119) | 2.0.119 | MIT OR Apache-2.0 |
| [syn](https://crates.io/crates/syn/3.0.10) | 3.0.10 | MIT OR Apache-2.0 |
| [sync_wrapper](https://crates.io/crates/sync_wrapper/1.0.3) | 1.0.3 | Apache-2.0 |
| [synstructure](https://crates.io/crates/synstructure/0.14.0) | 0.14.0 | MIT |
| [system-deps](https://crates.io/crates/system-deps/7.0.8) | 7.0.8 | MIT OR Apache-2.0 |
| [system-deps](https://crates.io/crates/system-deps/9.0.1) | 9.0.1 | MIT OR Apache-2.0 |
| [tao](https://crates.io/crates/tao/0.38.0) | 0.38.0 | Apache-2.0 |
| [tao-macros](https://crates.io/crates/tao-macros/0.1.4) | 0.1.4 | MIT OR Apache-2.0 |
| [target-lexicon](https://crates.io/crates/target-lexicon/0.13.5) | 0.13.5 | Apache-2.0 WITH LLVM-exception |
| [tauri](https://crates.io/crates/tauri/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [tauri-build](https://crates.io/crates/tauri-build/2.8.1) | 2.8.1 | Apache-2.0 OR MIT |
| [tauri-codegen](https://crates.io/crates/tauri-codegen/2.8.1) | 2.8.1 | Apache-2.0 OR MIT |
| [tauri-macros](https://crates.io/crates/tauri-macros/2.8.1) | 2.8.1 | Apache-2.0 OR MIT |
| [tauri-plugin](https://crates.io/crates/tauri-plugin/2.8.1) | 2.8.1 | Apache-2.0 OR MIT |
| [tauri-plugin-dialog](https://crates.io/crates/tauri-plugin-dialog/2.9.0) | 2.9.0 | Apache-2.0 OR MIT |
| [tauri-plugin-fs](https://crates.io/crates/tauri-plugin-fs/2.8.0) | 2.8.0 | Apache-2.0 OR MIT |
| [tauri-plugin-opener](https://crates.io/crates/tauri-plugin-opener/2.7.3) | 2.7.3 | Apache-2.0 OR MIT |
| [tauri-runtime](https://crates.io/crates/tauri-runtime/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [tauri-runtime-wry](https://crates.io/crates/tauri-runtime-wry/2.14.0) | 2.14.0 | Apache-2.0 OR MIT |
| [tauri-utils](https://crates.io/crates/tauri-utils/2.11.1) | 2.11.1 | Apache-2.0 OR MIT |
| [tauri-winres](https://crates.io/crates/tauri-winres/0.3.7) | 0.3.7 | MIT |
| [tempfile](https://crates.io/crates/tempfile/3.27.0) | 3.27.0 | MIT OR Apache-2.0 |
| [tendril](https://crates.io/crates/tendril/0.5.1) | 0.5.1 | MIT OR Apache-2.0 |
| [thiserror](https://crates.io/crates/thiserror/1.0.69) | 1.0.69 | MIT OR Apache-2.0 |
| [thiserror](https://crates.io/crates/thiserror/2.0.21) | 2.0.21 | MIT OR Apache-2.0 |
| [thiserror-impl](https://crates.io/crates/thiserror-impl/1.0.69) | 1.0.69 | MIT OR Apache-2.0 |
| [thiserror-impl](https://crates.io/crates/thiserror-impl/2.0.21) | 2.0.21 | MIT OR Apache-2.0 |
| [time](https://crates.io/crates/time/0.3.55) | 0.3.55 | MIT OR Apache-2.0 |
| [time-core](https://crates.io/crates/time-core/0.1.9) | 0.1.9 | MIT OR Apache-2.0 |
| [time-macros](https://crates.io/crates/time-macros/0.2.32) | 0.2.32 | MIT OR Apache-2.0 |
| [tinystr](https://crates.io/crates/tinystr/0.8.5) | 0.8.5 | Unicode-3.0 |
| [tinyvec](https://crates.io/crates/tinyvec/1.13.3) | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| [tokio](https://crates.io/crates/tokio/1.54.2) | 1.54.2 | MIT |
| [tokio-macros](https://crates.io/crates/tokio-macros/2.7.2) | 2.7.2 | MIT |
| [tokio-rustls](https://crates.io/crates/tokio-rustls/0.26.6) | 0.26.6 | MIT OR Apache-2.0 |
| [tokio-util](https://crates.io/crates/tokio-util/0.7.20) | 0.7.20 | MIT |
| [toml](https://crates.io/crates/toml/1.2.3+spec-1.1.0) | 1.2.3+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_datetime](https://crates.io/crates/toml_datetime/1.1.3+spec-1.1.0) | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_edit](https://crates.io/crates/toml_edit/0.25.22+spec-1.1.0) | 0.25.22+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_parser](https://crates.io/crates/toml_parser/1.1.7+spec-1.1.0) | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_writer](https://crates.io/crates/toml_writer/1.2.0+spec-1.1.0) | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 |
| [tower](https://crates.io/crates/tower/0.5.3) | 0.5.3 | MIT |
| [tower-http](https://crates.io/crates/tower-http/0.6.11) | 0.6.11 | MIT |
| [tower-layer](https://crates.io/crates/tower-layer/0.3.3) | 0.3.3 | MIT |
| [tower-service](https://crates.io/crates/tower-service/0.3.3) | 0.3.3 | MIT |
| [tracing](https://crates.io/crates/tracing/0.1.45) | 0.1.45 | MIT |
| [tracing-attributes](https://crates.io/crates/tracing-attributes/0.1.32) | 0.1.32 | MIT |
| [tracing-core](https://crates.io/crates/tracing-core/0.1.37) | 0.1.37 | MIT |
| [tray-icon](https://crates.io/crates/tray-icon/0.27.0) | 0.27.0 | MIT OR Apache-2.0 |
| [try-lock](https://crates.io/crates/try-lock/0.2.5) | 0.2.5 | MIT |
| [typeid](https://crates.io/crates/typeid/1.0.3) | 1.0.3 | MIT OR Apache-2.0 |
| [typenum](https://crates.io/crates/typenum/1.20.1) | 1.20.1 | MIT OR Apache-2.0 |
| [uds_windows](https://crates.io/crates/uds_windows/1.2.1) | 1.2.1 | MIT |
| [unicode-ident](https://crates.io/crates/unicode-ident/1.0.27) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [unicode-segmentation](https://crates.io/crates/unicode-segmentation/1.14.0) | 1.14.0 | MIT OR Apache-2.0 |
| [untrusted](https://crates.io/crates/untrusted/0.9.0) | 0.9.0 | ISC |
| [url](https://crates.io/crates/url/2.5.9) | 2.5.9 | MIT OR Apache-2.0 |
| [urlpattern](https://crates.io/crates/urlpattern/0.6.0) | 0.6.0 | MIT |
| [utf8_iter](https://crates.io/crates/utf8_iter/1.1.0) | 1.1.0 | Apache-2.0 OR MIT |
| [utf_types](https://crates.io/crates/utf_types/1.0.0) | 1.0.0 | Apache-2.0 OR MIT |
| [uuid](https://crates.io/crates/uuid/1.29.3) | 1.29.3 | Apache-2.0 OR MIT |
| [version-compare](https://crates.io/crates/version-compare/0.2.2) | 0.2.2 | MIT |
| [version_check](https://crates.io/crates/version_check/0.9.5) | 0.9.5 | MIT/Apache-2.0 |
| [vswhom](https://crates.io/crates/vswhom/0.1.0) | 0.1.0 | MIT |
| [vswhom-sys](https://crates.io/crates/vswhom-sys/0.1.3) | 0.1.3 | MIT |
| [walkdir](https://crates.io/crates/walkdir/2.5.1) | 2.5.1 | Unlicense/MIT |
| [want](https://crates.io/crates/want/0.3.2) | 0.3.2 | MIT |
| [wasi](https://crates.io/crates/wasi/0.11.1+wasi-snapshot-preview1) | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [wasip2](https://crates.io/crates/wasip2/1.0.4+wasi-0.2.12) | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [wasm-bindgen](https://crates.io/crates/wasm-bindgen/0.2.130) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-futures](https://crates.io/crates/wasm-bindgen-futures/0.4.80) | 0.4.80 | MIT OR Apache-2.0 |
| [wasm-bindgen-macro](https://crates.io/crates/wasm-bindgen-macro/0.2.130) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-macro-support](https://crates.io/crates/wasm-bindgen-macro-support/0.2.130) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-shared](https://crates.io/crates/wasm-bindgen-shared/0.2.130) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-streams](https://crates.io/crates/wasm-streams/0.5.0) | 0.5.0 | MIT OR Apache-2.0 |
| [web-sys](https://crates.io/crates/web-sys/0.3.107) | 0.3.107 | MIT OR Apache-2.0 |
| [web-time](https://crates.io/crates/web-time/1.1.0) | 1.1.0 | MIT OR Apache-2.0 |
| [web_atoms](https://crates.io/crates/web_atoms/0.3.0) | 0.3.0 | MIT OR Apache-2.0 |
| [webkit2gtk](https://crates.io/crates/webkit2gtk/3.1.0) | 3.1.0 | MIT |
| [webkit2gtk-sys](https://crates.io/crates/webkit2gtk-sys/3.1.0) | 3.1.0 | MIT |
| [webpki-roots](https://crates.io/crates/webpki-roots/1.0.12) | 1.0.12 | CDLA-Permissive-2.0 |
| [webview2-com](https://crates.io/crates/webview2-com/0.39.1) | 0.39.1 | MIT |
| [webview2-com-macros](https://crates.io/crates/webview2-com-macros/0.8.1) | 0.8.1 | MIT |
| [webview2-com-sys](https://crates.io/crates/webview2-com-sys/0.39.1) | 0.39.1 | MIT |
| [winapi](https://crates.io/crates/winapi/0.3.9) | 0.3.9 | MIT/Apache-2.0 |
| [winapi-i686-pc-windows-gnu](https://crates.io/crates/winapi-i686-pc-windows-gnu/0.4.0) | 0.4.0 | MIT/Apache-2.0 |
| [winapi-util](https://crates.io/crates/winapi-util/0.1.11) | 0.1.11 | Unlicense OR MIT |
| [winapi-x86_64-pc-windows-gnu](https://crates.io/crates/winapi-x86_64-pc-windows-gnu/0.4.0) | 0.4.0 | MIT/Apache-2.0 |
| [window-vibrancy](https://crates.io/crates/window-vibrancy/0.8.1) | 0.8.1 | Apache-2.0 OR MIT |
| [windows](https://crates.io/crates/windows/0.62.2) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-collections](https://crates.io/crates/windows-collections/0.3.2) | 0.3.2 | MIT OR Apache-2.0 |
| [windows-core](https://crates.io/crates/windows-core/0.62.2) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-future](https://crates.io/crates/windows-future/0.3.2) | 0.3.2 | MIT OR Apache-2.0 |
| [windows-implement](https://crates.io/crates/windows-implement/0.60.2) | 0.60.2 | MIT OR Apache-2.0 |
| [windows-interface](https://crates.io/crates/windows-interface/0.59.3) | 0.59.3 | MIT OR Apache-2.0 |
| [windows-link](https://crates.io/crates/windows-link/0.2.1) | 0.2.1 | MIT OR Apache-2.0 |
| [windows-link](https://crates.io/crates/windows-link/0.101.0) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-numerics](https://crates.io/crates/windows-numerics/0.3.1) | 0.3.1 | MIT OR Apache-2.0 |
| [windows-result](https://crates.io/crates/windows-result/0.4.1) | 0.4.1 | MIT OR Apache-2.0 |
| [windows-strings](https://crates.io/crates/windows-strings/0.5.1) | 0.5.1 | MIT OR Apache-2.0 |
| [windows-sys](https://crates.io/crates/windows-sys/0.45.0) | 0.45.0 | MIT OR Apache-2.0 |
| [windows-sys](https://crates.io/crates/windows-sys/0.52.0) | 0.52.0 | MIT OR Apache-2.0 |
| [windows-sys](https://crates.io/crates/windows-sys/0.59.0) | 0.59.0 | MIT OR Apache-2.0 |
| [windows-sys](https://crates.io/crates/windows-sys/0.61.2) | 0.61.2 | MIT OR Apache-2.0 |
| [windows-sys](https://crates.io/crates/windows-sys/0.101.0) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-targets](https://crates.io/crates/windows-targets/0.42.2) | 0.42.2 | MIT OR Apache-2.0 |
| [windows-targets](https://crates.io/crates/windows-targets/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [windows-threading](https://crates.io/crates/windows-threading/0.2.1) | 0.2.1 | MIT OR Apache-2.0 |
| [windows-version](https://crates.io/crates/windows-version/0.1.7) | 0.1.7 | MIT OR Apache-2.0 |
| [windows_aarch64_gnullvm](https://crates.io/crates/windows_aarch64_gnullvm/0.42.2) | 0.42.2 | MIT OR Apache-2.0 |
| [windows_aarch64_gnullvm](https://crates.io/crates/windows_aarch64_gnullvm/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_aarch64_msvc](https://crates.io/crates/windows_aarch64_msvc/0.42.2) | 0.42.2 | MIT OR Apache-2.0 |
| [windows_aarch64_msvc](https://crates.io/crates/windows_aarch64_msvc/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_i686_gnu](https://crates.io/crates/windows_i686_gnu/0.42.2) | 0.42.2 | MIT OR Apache-2.0 |
| [windows_i686_gnu](https://crates.io/crates/windows_i686_gnu/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_i686_gnullvm](https://crates.io/crates/windows_i686_gnullvm/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_i686_msvc](https://crates.io/crates/windows_i686_msvc/0.42.2) | 0.42.2 | MIT OR Apache-2.0 |
| [windows_i686_msvc](https://crates.io/crates/windows_i686_msvc/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_x86_64_gnu](https://crates.io/crates/windows_x86_64_gnu/0.42.2) | 0.42.2 | MIT OR Apache-2.0 |
| [windows_x86_64_gnu](https://crates.io/crates/windows_x86_64_gnu/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_x86_64_gnullvm](https://crates.io/crates/windows_x86_64_gnullvm/0.42.2) | 0.42.2 | MIT OR Apache-2.0 |
| [windows_x86_64_gnullvm](https://crates.io/crates/windows_x86_64_gnullvm/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_x86_64_msvc](https://crates.io/crates/windows_x86_64_msvc/0.42.2) | 0.42.2 | MIT OR Apache-2.0 |
| [windows_x86_64_msvc](https://crates.io/crates/windows_x86_64_msvc/0.52.6) | 0.52.6 | MIT OR Apache-2.0 |
| [winnow](https://crates.io/crates/winnow/1.0.5) | 1.0.5 | MIT |
| [winreg](https://crates.io/crates/winreg/0.56.0) | 0.56.0 | MIT |
| [wit-bindgen](https://crates.io/crates/wit-bindgen/0.57.1) | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [writeable](https://crates.io/crates/writeable/0.6.4) | 0.6.4 | Unicode-3.0 |
| [wry](https://crates.io/crates/wry/0.58.2) | 0.58.2 | Apache-2.0 OR MIT |
| [x11](https://crates.io/crates/x11/2.21.0) | 2.21.0 | MIT |
| [x11-dl](https://crates.io/crates/x11-dl/2.21.0) | 2.21.0 | MIT |
| [yoke](https://crates.io/crates/yoke/0.8.4) | 0.8.4 | Unicode-3.0 |
| [yoke-derive](https://crates.io/crates/yoke-derive/0.8.4) | 0.8.4 | Unicode-3.0 |
| [zbus](https://crates.io/crates/zbus/5.19.0) | 5.19.0 | MIT |
| [zbus_macros](https://crates.io/crates/zbus_macros/5.19.0) | 5.19.0 | MIT |
| [zbus_names](https://crates.io/crates/zbus_names/4.3.5) | 4.3.5 | MIT |
| [zcheapstr](https://crates.io/crates/zcheapstr/1.4.0) | 1.4.0 | MIT |
| [zerofrom](https://crates.io/crates/zerofrom/0.1.8) | 0.1.8 | Unicode-3.0 |
| [zerofrom-derive](https://crates.io/crates/zerofrom-derive/0.1.8) | 0.1.8 | Unicode-3.0 |
| [zeroize](https://crates.io/crates/zeroize/1.9.2) | 1.9.2 | Apache-2.0 OR MIT |
| [zerotrie](https://crates.io/crates/zerotrie/0.2.5) | 0.2.5 | Unicode-3.0 |
| [zerovec](https://crates.io/crates/zerovec/0.11.9) | 0.11.9 | Unicode-3.0 |
| [zerovec-derive](https://crates.io/crates/zerovec-derive/0.11.7) | 0.11.7 | Unicode-3.0 |
| [zip](https://crates.io/crates/zip/2.6.1) | 2.6.1 | MIT |
| [zlib-rs](https://crates.io/crates/zlib-rs/0.6.10) | 0.6.10 | Zlib |
| [zmij](https://crates.io/crates/zmij/1.0.23) | 1.0.23 | MIT |
| [zopfli](https://crates.io/crates/zopfli/0.8.4) | 0.8.4 | Apache-2.0 |
| [zune-core](https://crates.io/crates/zune-core/0.5.5) | 0.5.5 | MIT OR Apache-2.0 OR Zlib |
| [zune-jpeg](https://crates.io/crates/zune-jpeg/0.5.17) | 0.5.17 | MIT OR Apache-2.0 OR Zlib |
| [zvariant](https://crates.io/crates/zvariant/5.15.1) | 5.15.1 | MIT |
| [zvariant_derive](https://crates.io/crates/zvariant_derive/5.15.1) | 5.15.1 | MIT |
| [zvariant_utils](https://crates.io/crates/zvariant_utils/4.2.0) | 4.2.0 | MIT |

### npm packages (177)

| Package | Version | License |
| --- | --- | --- |
| [@babel/code-frame](https://www.npmjs.com/package/@babel/code-frame/v/7.29.20) | 7.29.20 | MIT |
| [@babel/compat-data](https://www.npmjs.com/package/@babel/compat-data/v/7.29.17) | 7.29.17 | MIT |
| [@babel/core](https://www.npmjs.com/package/@babel/core/v/7.29.21) | 7.29.21 | MIT |
| [@babel/generator](https://www.npmjs.com/package/@babel/generator/v/7.29.21) | 7.29.21 | MIT |
| [@babel/helper-compilation-targets](https://www.npmjs.com/package/@babel/helper-compilation-targets/v/7.29.17) | 7.29.17 | MIT |
| [@babel/helper-globals](https://www.npmjs.com/package/@babel/helper-globals/v/7.29.17) | 7.29.17 | MIT |
| [@babel/helper-module-imports](https://www.npmjs.com/package/@babel/helper-module-imports/v/7.29.17) | 7.29.17 | MIT |
| [@babel/helper-module-transforms](https://www.npmjs.com/package/@babel/helper-module-transforms/v/7.29.20) | 7.29.20 | MIT |
| [@babel/helper-plugin-utils](https://www.npmjs.com/package/@babel/helper-plugin-utils/v/7.29.17) | 7.29.17 | MIT |
| [@babel/helper-string-parser](https://www.npmjs.com/package/@babel/helper-string-parser/v/7.29.20) | 7.29.20 | MIT |
| [@babel/helper-validator-identifier](https://www.npmjs.com/package/@babel/helper-validator-identifier/v/7.29.20) | 7.29.20 | MIT |
| [@babel/helper-validator-option](https://www.npmjs.com/package/@babel/helper-validator-option/v/7.29.17) | 7.29.17 | MIT |
| [@babel/helpers](https://www.npmjs.com/package/@babel/helpers/v/7.29.20) | 7.29.20 | MIT |
| [@babel/parser](https://www.npmjs.com/package/@babel/parser/v/7.29.21) | 7.29.21 | MIT |
| [@babel/plugin-transform-react-jsx-self](https://www.npmjs.com/package/@babel/plugin-transform-react-jsx-self/v/7.29.7) | 7.29.7 | MIT |
| [@babel/plugin-transform-react-jsx-source](https://www.npmjs.com/package/@babel/plugin-transform-react-jsx-source/v/7.29.7) | 7.29.7 | MIT |
| [@babel/template](https://www.npmjs.com/package/@babel/template/v/7.29.17) | 7.29.17 | MIT |
| [@babel/traverse](https://www.npmjs.com/package/@babel/traverse/v/7.29.20) | 7.29.20 | MIT |
| [@babel/types](https://www.npmjs.com/package/@babel/types/v/7.29.20) | 7.29.20 | MIT |
| [@esbuild/aix-ppc64](https://www.npmjs.com/package/@esbuild/aix-ppc64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/android-arm](https://www.npmjs.com/package/@esbuild/android-arm/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/android-arm64](https://www.npmjs.com/package/@esbuild/android-arm64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/android-x64](https://www.npmjs.com/package/@esbuild/android-x64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/darwin-arm64](https://www.npmjs.com/package/@esbuild/darwin-arm64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/darwin-x64](https://www.npmjs.com/package/@esbuild/darwin-x64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/freebsd-arm64](https://www.npmjs.com/package/@esbuild/freebsd-arm64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/freebsd-x64](https://www.npmjs.com/package/@esbuild/freebsd-x64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-arm](https://www.npmjs.com/package/@esbuild/linux-arm/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-arm64](https://www.npmjs.com/package/@esbuild/linux-arm64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-ia32](https://www.npmjs.com/package/@esbuild/linux-ia32/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-loong64](https://www.npmjs.com/package/@esbuild/linux-loong64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-mips64el](https://www.npmjs.com/package/@esbuild/linux-mips64el/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-ppc64](https://www.npmjs.com/package/@esbuild/linux-ppc64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-riscv64](https://www.npmjs.com/package/@esbuild/linux-riscv64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-s390x](https://www.npmjs.com/package/@esbuild/linux-s390x/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/linux-x64](https://www.npmjs.com/package/@esbuild/linux-x64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/netbsd-arm64](https://www.npmjs.com/package/@esbuild/netbsd-arm64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/netbsd-x64](https://www.npmjs.com/package/@esbuild/netbsd-x64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/openbsd-arm64](https://www.npmjs.com/package/@esbuild/openbsd-arm64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/openbsd-x64](https://www.npmjs.com/package/@esbuild/openbsd-x64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/openharmony-arm64](https://www.npmjs.com/package/@esbuild/openharmony-arm64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/sunos-x64](https://www.npmjs.com/package/@esbuild/sunos-x64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/win32-arm64](https://www.npmjs.com/package/@esbuild/win32-arm64/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/win32-ia32](https://www.npmjs.com/package/@esbuild/win32-ia32/v/0.25.12) | 0.25.12 | MIT |
| [@esbuild/win32-x64](https://www.npmjs.com/package/@esbuild/win32-x64/v/0.25.12) | 0.25.12 | MIT |
| [@jridgewell/gen-mapping](https://www.npmjs.com/package/@jridgewell/gen-mapping/v/0.3.13) | 0.3.13 | MIT |
| [@jridgewell/remapping](https://www.npmjs.com/package/@jridgewell/remapping/v/2.3.5) | 2.3.5 | MIT |
| [@jridgewell/resolve-uri](https://www.npmjs.com/package/@jridgewell/resolve-uri/v/3.1.3) | 3.1.3 | MIT |
| [@jridgewell/sourcemap-codec](https://www.npmjs.com/package/@jridgewell/sourcemap-codec/v/1.6.0) | 1.6.0 | MIT |
| [@jridgewell/trace-mapping](https://www.npmjs.com/package/@jridgewell/trace-mapping/v/0.3.31) | 0.3.31 | MIT |
| [@rolldown/pluginutils](https://www.npmjs.com/package/@rolldown/pluginutils/v/1.0.0-beta.27) | 1.0.0-beta.27 | MIT |
| [@rollup/rollup-android-arm-eabi](https://www.npmjs.com/package/@rollup/rollup-android-arm-eabi/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-android-arm64](https://www.npmjs.com/package/@rollup/rollup-android-arm64/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-android-x64](https://www.npmjs.com/package/@rollup/rollup-android-x64/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-darwin-arm64](https://www.npmjs.com/package/@rollup/rollup-darwin-arm64/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-darwin-x64](https://www.npmjs.com/package/@rollup/rollup-darwin-x64/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-freebsd-arm64](https://www.npmjs.com/package/@rollup/rollup-freebsd-arm64/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-freebsd-x64](https://www.npmjs.com/package/@rollup/rollup-freebsd-x64/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-arm-gnueabihf](https://www.npmjs.com/package/@rollup/rollup-linux-arm-gnueabihf/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-arm-musleabihf](https://www.npmjs.com/package/@rollup/rollup-linux-arm-musleabihf/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-arm64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-arm64-gnu/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-arm64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-arm64-musl/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-loong64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-loong64-gnu/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-loong64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-loong64-musl/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-ppc64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-ppc64-gnu/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-ppc64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-ppc64-musl/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-riscv64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-riscv64-gnu/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-riscv64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-riscv64-musl/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-s390x-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-s390x-gnu/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-x64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-x64-gnu/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-linux-x64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-x64-musl/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-openbsd-x64](https://www.npmjs.com/package/@rollup/rollup-openbsd-x64/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-openharmony-arm64](https://www.npmjs.com/package/@rollup/rollup-openharmony-arm64/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-win32-arm64-msvc](https://www.npmjs.com/package/@rollup/rollup-win32-arm64-msvc/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-win32-ia32-msvc](https://www.npmjs.com/package/@rollup/rollup-win32-ia32-msvc/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-win32-x64-gnu](https://www.npmjs.com/package/@rollup/rollup-win32-x64-gnu/v/4.71.1) | 4.71.1 | MIT |
| [@rollup/rollup-win32-x64-msvc](https://www.npmjs.com/package/@rollup/rollup-win32-x64-msvc/v/4.71.1) | 4.71.1 | MIT |
| [@tailwindcss/node](https://www.npmjs.com/package/@tailwindcss/node/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide](https://www.npmjs.com/package/@tailwindcss/oxide/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-android-arm64](https://www.npmjs.com/package/@tailwindcss/oxide-android-arm64/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-darwin-arm64](https://www.npmjs.com/package/@tailwindcss/oxide-darwin-arm64/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-darwin-x64](https://www.npmjs.com/package/@tailwindcss/oxide-darwin-x64/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-freebsd-x64](https://www.npmjs.com/package/@tailwindcss/oxide-freebsd-x64/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-linux-arm-gnueabihf](https://www.npmjs.com/package/@tailwindcss/oxide-linux-arm-gnueabihf/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-linux-arm64-gnu](https://www.npmjs.com/package/@tailwindcss/oxide-linux-arm64-gnu/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-linux-arm64-musl](https://www.npmjs.com/package/@tailwindcss/oxide-linux-arm64-musl/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-linux-x64-gnu](https://www.npmjs.com/package/@tailwindcss/oxide-linux-x64-gnu/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-linux-x64-musl](https://www.npmjs.com/package/@tailwindcss/oxide-linux-x64-musl/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-wasm32-wasi](https://www.npmjs.com/package/@tailwindcss/oxide-wasm32-wasi/v/4.3.5) | 4.3.5 | MIT |
| [@emnapi/core](https://www.npmjs.com/package/@emnapi/core/v/1.11.3) | 1.11.3 | MIT |
| [@emnapi/runtime](https://www.npmjs.com/package/@emnapi/runtime/v/1.11.3) | 1.11.3 | MIT |
| [@emnapi/wasi-threads](https://www.npmjs.com/package/@emnapi/wasi-threads/v/1.2.3) | 1.2.3 | MIT |
| [@napi-rs/wasm-runtime](https://www.npmjs.com/package/@napi-rs/wasm-runtime/v/1.2.2) | 1.2.2 | MIT |
| [@tybys/wasm-util](https://www.npmjs.com/package/@tybys/wasm-util/v/0.10.3) | 0.10.3 | MIT |
| [tslib](https://www.npmjs.com/package/tslib/v/2.8.1) | 2.8.1 | 0BSD |
| [@tailwindcss/oxide-win32-arm64-msvc](https://www.npmjs.com/package/@tailwindcss/oxide-win32-arm64-msvc/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/oxide-win32-x64-msvc](https://www.npmjs.com/package/@tailwindcss/oxide-win32-x64-msvc/v/4.3.5) | 4.3.5 | MIT |
| [@tailwindcss/vite](https://www.npmjs.com/package/@tailwindcss/vite/v/4.3.5) | 4.3.5 | MIT |
| [@tauri-apps/api](https://www.npmjs.com/package/@tauri-apps/api/v/2.13.0) | 2.13.0 | Apache-2.0 OR MIT |
| [@tauri-apps/cli](https://www.npmjs.com/package/@tauri-apps/cli/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-darwin-arm64](https://www.npmjs.com/package/@tauri-apps/cli-darwin-arm64/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-darwin-x64](https://www.npmjs.com/package/@tauri-apps/cli-darwin-x64/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-linux-arm-gnueabihf](https://www.npmjs.com/package/@tauri-apps/cli-linux-arm-gnueabihf/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-linux-arm64-gnu](https://www.npmjs.com/package/@tauri-apps/cli-linux-arm64-gnu/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-linux-arm64-musl](https://www.npmjs.com/package/@tauri-apps/cli-linux-arm64-musl/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-linux-riscv64-gnu](https://www.npmjs.com/package/@tauri-apps/cli-linux-riscv64-gnu/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-linux-x64-gnu](https://www.npmjs.com/package/@tauri-apps/cli-linux-x64-gnu/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-linux-x64-musl](https://www.npmjs.com/package/@tauri-apps/cli-linux-x64-musl/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-win32-arm64-msvc](https://www.npmjs.com/package/@tauri-apps/cli-win32-arm64-msvc/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-win32-ia32-msvc](https://www.npmjs.com/package/@tauri-apps/cli-win32-ia32-msvc/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/cli-win32-x64-msvc](https://www.npmjs.com/package/@tauri-apps/cli-win32-x64-msvc/v/2.13.1) | 2.13.1 | Apache-2.0 OR MIT |
| [@tauri-apps/plugin-dialog](https://www.npmjs.com/package/@tauri-apps/plugin-dialog/v/2.9.0) | 2.9.0 | MIT OR Apache-2.0 |
| [@tauri-apps/plugin-opener](https://www.npmjs.com/package/@tauri-apps/plugin-opener/v/2.7.3) | 2.7.3 | MIT OR Apache-2.0 |
| [@types/babel__core](https://www.npmjs.com/package/@types/babel__core/v/7.20.5) | 7.20.5 | MIT |
| [@types/babel__generator](https://www.npmjs.com/package/@types/babel__generator/v/7.27.1) | 7.27.1 | MIT |
| [@types/babel__template](https://www.npmjs.com/package/@types/babel__template/v/7.4.4) | 7.4.4 | MIT |
| [@types/babel__traverse](https://www.npmjs.com/package/@types/babel__traverse/v/7.28.0) | 7.28.0 | MIT |
| [@types/estree](https://www.npmjs.com/package/@types/estree/v/1.0.11) | 1.0.11 | MIT |
| [@types/node](https://www.npmjs.com/package/@types/node/v/22.20.8) | 22.20.8 | MIT |
| [@types/react](https://www.npmjs.com/package/@types/react/v/19.3.4) | 19.3.4 | MIT |
| [@types/react-dom](https://www.npmjs.com/package/@types/react-dom/v/19.3.0) | 19.3.0 | MIT |
| [@vitejs/plugin-react](https://www.npmjs.com/package/@vitejs/plugin-react/v/4.7.0) | 4.7.0 | MIT |
| [baseline-browser-mapping](https://www.npmjs.com/package/baseline-browser-mapping/v/2.11.45) | 2.11.45 | Apache-2.0 |
| [browserslist](https://www.npmjs.com/package/browserslist/v/4.29.6) | 4.29.6 | MIT |
| [caniuse-lite](https://www.npmjs.com/package/caniuse-lite/v/1.0.30001835) | 1.0.30001835 | CC-BY-4.0 |
| [convert-source-map](https://www.npmjs.com/package/convert-source-map/v/2.0.0) | 2.0.0 | MIT |
| [csstype](https://www.npmjs.com/package/csstype/v/3.2.4) | 3.2.4 | MIT |
| [debug](https://www.npmjs.com/package/debug/v/4.4.3) | 4.4.3 | MIT |
| [detect-libc](https://www.npmjs.com/package/detect-libc/v/2.1.2) | 2.1.2 | Apache-2.0 |
| [electron-to-chromium](https://www.npmjs.com/package/electron-to-chromium/v/1.5.513) | 1.5.513 | ISC |
| [enhanced-resolve](https://www.npmjs.com/package/enhanced-resolve/v/5.27.3) | 5.27.3 | MIT |
| [esbuild](https://www.npmjs.com/package/esbuild/v/0.25.12) | 0.25.12 | MIT |
| [escalade](https://www.npmjs.com/package/escalade/v/3.2.0) | 3.2.0 | MIT |
| [fdir](https://www.npmjs.com/package/fdir/v/6.5.0) | 6.5.0 | MIT |
| [fsevents](https://www.npmjs.com/package/fsevents/v/2.3.3) | 2.3.3 | MIT |
| [gensync](https://www.npmjs.com/package/gensync/v/1.0.0-beta.2) | 1.0.0-beta.2 | MIT |
| [graceful-fs](https://www.npmjs.com/package/graceful-fs/v/4.2.12) | 4.2.12 | BlueOak-1.0.0 |
| [jiti](https://www.npmjs.com/package/jiti/v/2.7.0) | 2.7.0 | MIT |
| [js-tokens](https://www.npmjs.com/package/js-tokens/v/4.0.0) | 4.0.0 | MIT |
| [jsesc](https://www.npmjs.com/package/jsesc/v/3.1.0) | 3.1.0 | MIT |
| [json5](https://www.npmjs.com/package/json5/v/2.2.3) | 2.2.3 | MIT |
| [lightningcss](https://www.npmjs.com/package/lightningcss/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-android-arm64](https://www.npmjs.com/package/lightningcss-android-arm64/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-darwin-arm64](https://www.npmjs.com/package/lightningcss-darwin-arm64/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-darwin-x64](https://www.npmjs.com/package/lightningcss-darwin-x64/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-freebsd-x64](https://www.npmjs.com/package/lightningcss-freebsd-x64/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-linux-arm-gnueabihf](https://www.npmjs.com/package/lightningcss-linux-arm-gnueabihf/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-linux-arm64-gnu](https://www.npmjs.com/package/lightningcss-linux-arm64-gnu/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-linux-arm64-musl](https://www.npmjs.com/package/lightningcss-linux-arm64-musl/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-linux-x64-gnu](https://www.npmjs.com/package/lightningcss-linux-x64-gnu/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-linux-x64-musl](https://www.npmjs.com/package/lightningcss-linux-x64-musl/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-win32-arm64-msvc](https://www.npmjs.com/package/lightningcss-win32-arm64-msvc/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lightningcss-win32-x64-msvc](https://www.npmjs.com/package/lightningcss-win32-x64-msvc/v/1.33.0) | 1.33.0 | MPL-2.0 |
| [lru-cache](https://www.npmjs.com/package/lru-cache/v/5.1.1) | 5.1.1 | ISC |
| [lucide-react](https://www.npmjs.com/package/lucide-react/v/0.475.0) | 0.475.0 | ISC |
| [magic-string](https://www.npmjs.com/package/magic-string/v/1.5.1) | 1.5.1 | MIT |
| [ms](https://www.npmjs.com/package/ms/v/2.1.3) | 2.1.3 | MIT |
| [nanoid](https://www.npmjs.com/package/nanoid/v/3.3.20) | 3.3.20 | MIT |
| [node-releases](https://www.npmjs.com/package/node-releases/v/2.0.70) | 2.0.70 | MIT |
| [picocolors](https://www.npmjs.com/package/picocolors/v/1.1.1) | 1.1.1 | ISC |
| [picomatch](https://www.npmjs.com/package/picomatch/v/4.0.7) | 4.0.7 | MIT |
| [postcss](https://www.npmjs.com/package/postcss/v/8.5.35) | 8.5.35 | MIT |
| [react](https://www.npmjs.com/package/react/v/19.3.1) | 19.3.1 | MIT |
| [react-dom](https://www.npmjs.com/package/react-dom/v/19.3.1) | 19.3.1 | MIT |
| [react-refresh](https://www.npmjs.com/package/react-refresh/v/0.17.0) | 0.17.0 | MIT |
| [rollup](https://www.npmjs.com/package/rollup/v/4.71.1) | 4.71.1 | MIT |
| [scheduler](https://www.npmjs.com/package/scheduler/v/0.28.0) | 0.28.0 | MIT |
| [semver](https://www.npmjs.com/package/semver/v/6.3.2) | 6.3.2 | ISC |
| [source-map-js](https://www.npmjs.com/package/source-map-js/v/1.3.0) | 1.3.0 | BSD-3-Clause |
| [tailwindcss](https://www.npmjs.com/package/tailwindcss/v/4.3.5) | 4.3.5 | MIT |
| [tapable](https://www.npmjs.com/package/tapable/v/2.3.6) | 2.3.6 | MIT |
| [tinyglobby](https://www.npmjs.com/package/tinyglobby/v/0.2.17) | 0.2.17 | MIT |
| [typescript](https://www.npmjs.com/package/typescript/v/5.9.3) | 5.9.3 | Apache-2.0 |
| [undici-types](https://www.npmjs.com/package/undici-types/v/6.21.0) | 6.21.0 | MIT |
| [update-browserslist-db](https://www.npmjs.com/package/update-browserslist-db/v/1.4.0) | 1.4.0 | MIT |
| [vite](https://www.npmjs.com/package/vite/v/6.4.6) | 6.4.6 | MIT |
| [yallist](https://www.npmjs.com/package/yallist/v/3.1.1) | 3.1.1 | ISC |
