# Android Feed development environment

Status 2026-12-05, verified on the primary Omarchy host. This guide covers the development VM,
toolchain, build, install and reload loop for `apps/feed-android`. It does not cover Android VPN
forwarding: the VPN service is compiled but not declared in the manifest, so this build cannot
capture or forward traffic (see "Gated VPN path").

## One entry point

```sh
cd apps/feed-android
tools/pf-android up        # start or reconnect the VM, wait for boot, connect adb
tools/pf-android run       # build, install and launch the debug app
tools/pf-android watch     # edit sources; each save rebuilds, reinstalls and relaunches
tools/pf-android status    # container, VM, adb, guest build, installed package, focus
tools/pf-android down      # stop the VM (disks kept) and its container
```

Other commands: `setup` (download and verify everything below), `build`, `check` (assemble, unit
tests, lint), `install`, `launch`, `reload` (one timed cycle), `shot NAME`, `logs`, `display`,
`env`, `adb ...`, `gradle ...`. `tools/pf-android --help` prints the list.

Everything that is not source lives in `$PF_MOBILE_DEV` (default
`~/Projects/packetflow-mobile-dev`): toolchains, SDK, Gradle caches, the Podman image store, the
guest build, VM disks, logs and evidence. Nothing there is committed.

## Host and why this VM

| Fact | Value |
|---|---|
| Host | Apple M1 (Firestorm/Icestorm), 8 cores, 15 GiB RAM, Arch Linux ARM (Omarchy), kernel 7.3.0, 16 KiB pages |
| KVM | `/dev/kvm` usable rootless; kernel reports 36-bit IPA limit and a non-architectural vGIC |
| Also used | `/dev/vhost-vsock`, `/dev/vhost-net`, `/dev/net/tun`, rootless Podman 6.2.1, `qemu-user-static` with binfmt |
| Not available | passwordless sudo (none is needed) |

The Android Emulator is not an option here: Google's SDK repository (`repository2-3.xml`) publishes
emulator builds for Linux x86_64, macOS and Windows aarch64, and none for Linux aarch64. The SDK's
Linux platform-tools and build-tools are x86_64 too.

Google's supported virtual device for Linux arm64 hosts is **Cuttlefish**. Google publishes the
`cuttlefish-orchestration` container image (Debian 13, x86_64 and ARM64) and its `podcvd` launcher
runs each device in a rootless Podman container. `podcvd` itself ships only as a Debian package, so
`pf-android` runs the same image with the same devices, capabilities and port layout that `podcvd`
uses (`container/src/podcvd/internal/{container,host}.go` in google/android-cuttlefish), bound to
127.0.0.1.

| VM | Value |
|---|---|
| Guest | AOSP `aosp_cf_arm64_only_phone-userdebug`, build 17087704 from `aosp-android-latest-release` (fetched with `cvd fetch` from ci.android.com) |
| Android | 17, API 37, `arm64-v8a`, fingerprint `generic/aosp_cf_arm64_only_phone/vsoc_arm64_only:17/CP4A.261205.010/17087704:userdebug/test-keys` |
| Guest kernel | 6.18.32-android17 (4 KiB pages) |
| VMM | crosvm under KVM (hardware virtualization, not TCG), from cuttlefish-base 1.58~git202611100435.799e214f |
| Shape | 4 vCPU, 4096 MB, 720 x 1348 at 280 dpi, `--gpu_mode=guest_swiftshader` (software rendering in the guest) |
| Access | adb `127.0.0.1:6520`; browser display (WebRTC) `https://127.0.0.1:11443/` with a self-signed certificate |
| Boot | first boot about 2 min; later boots about 10-15 s (`up` measured 11-12 s end to end) |

The device is identified everywhere as a virtual device: model `Cuttlefish arm64 phone 64-bit only`.
It is not a physical phone, and nothing here proves behaviour on physical Android hardware.

## Pinned toolchain

| Component | Version | Source and verification |
|---|---|---|
| JDK | Temurin 21.0.13.1+2, linux aarch64 | Adoptium GitHub release, SHA-256 `8c72816a…fe54b1` (Adoptium API) |
| Gradle | 9.6.1 (wrapper) | services.gradle.org, `distributionSha256Sum` `9c0f7fae…9e14` in `gradle-wrapper.properties` |
| Android Gradle Plugin | 9.5.3 | Google Maven; AGP 9.5 requires Gradle >= 9.6.0, Build Tools 36.0.0, JDK 17+, max API 37 (AGP 9.5 release notes) |
| Kotlin | AGP 9 built-in Kotlin support (no separate plugin) | resolved by AGP |
| SDK platform | `platforms;android-37.0` r2 (compile and target SDK 37), `minSdk 30` | sdkmanager (SHA-1 from Google's repository manifest) |
| Build tools | `build-tools;36.0.0` | sdkmanager |
| cmdline-tools | 20.0 (`commandlinetools-linux-14742923`), SHA-1 `48833c34…1b27` | 23.0 and 24.0 replace `sdkmanager` with a wrapper around an x86_64-only `android` binary, so they cannot run on this host |
| aapt2 | `com.android.tools.build:aapt2:9.5.3-16666295:linux`, SHA-256 `fa1014cb…d08f` | official x86_64 binary run through `qemu-x86_64-static` with a minimal Debian trixie amd64 sysroot (`libc6 2.41-12+deb13u5`, `libgcc-s1 14.2.0-19`, SHA-256 from the trixie Packages index); wired in with `android.aapt2FromMavenOverride` in `$GRADLE_USER_HOME/gradle.properties` |
| adb | 36.0.0 (`Version 36.0.0-cuttlefish_common`), native arm64 | copied from the image's `cuttlefish-base` package (`/usr/lib/cuttlefish-common/bin/adb`) |
| Container image | `cuttlefish-orchestration@sha256:7d3aba4d34acd9a518558f143daced0283a837b99f2f7f63641226b4df47c351` (stable channel, created 2026-11-10) | us-docker.pkg.dev/android-cuttlefish-artifacts |
| Guest build | 17087704 | `cvd fetch --default_build=17087704/aosp_cf_arm64_only_phone-userdebug` |

AGP also installed `platform-tools` 37.0.3 (x86_64) into the SDK on first build; `pf-android` uses
the native adb instead.

## The app

- Standard single-module Gradle project at `apps/feed-android`, application id
  `dev.packetflow.feed`, version `0.1.0-dev` (1).
- **UI stack: Android framework Views and Kotlin, no AndroidX or Compose.** A minimal shell does
  not need them; it keeps the APK and the incremental build small (which is what makes the reload
  loop fast), and it adds no runtime dependencies to pin. Compose remains possible later. Its
  Live Edit feature would not help on this host, because it runs only inside Android Studio, which
  Google ships for Linux only as x86_64.
- `MainActivity` renders values it reads at runtime: version and variant from PackageManager,
  Android release, API, ABI and model from `android.os.Build`, and VPN state from the existing
  `vpn` glue (`VpnConsent.isGranted`, `PacketFlowVpnService.lastState/lastCounters/lastFailure`).
  State is re-read in `onResume` and by the Refresh button. No counter is shown unless a tunnel ran.
  The formatting lives in `ui/FeedStatus.kt` and is unit-tested on the JVM.
- A development-only banner comes from `app/src/debug/res/values/dev.xml`. It is shown only when
  the app is debuggable, and the release build's string is empty.

### Gated VPN path

`PacketFlowVpnService` is compiled but deliberately **not declared** in `AndroidManifest.xml`, so
neither the app nor the system can start it, and connectivity cannot be black-holed. The UI reports
`vpn service: not declared (gated)`. Declaring it (with `BIND_VPN_SERVICE` and the
`android.net.VpnService` filter) is a separate milestone after Android TUN forwarding is verified.

The first Android compile of the existing VPN glue failed: `VpnService.Builder()` cannot be called
from inside the service, because `Builder` is an inner class. The fix was `Builder()`, a one-line
change made under a recorded h1 ownership transfer. The service also still uses deprecated
`stopForeground(Boolean)` and `Notification.Builder.addAction(int, …)`; those compile with
warnings and are left to the VPN owner.

## Reload loop: what it is, what it is not

**Mechanism.** `pf-android watch` polls `app/src/**` once a second. On a change it runs Gradle's
incremental `assembleDebug` with the warm Gradle daemon and configuration cache, then
`adb install -r -t` (streamed install), then `am start -S -W`, which force-stops the app, starts
`MainActivity` and waits for its first frame. If the APK hash did not change, it skips the install.

**This is not hot reload or HMR.** The app process is killed and restarted, so in-memory and
Activity state are lost. It is also not Android Studio's Apply Changes (code or resource swap
into the running process) or Compose Live Edit. Both are Android Studio features, and Android
Studio has no Linux aarch64 build. The accurate name is *incremental rebuild + reinstall +
relaunch*. Genuine HMR is not available for this stack on this host. It would need an x86_64
Android Studio host, or another UI runtime with its own reload protocol, which this change does not
adopt.

**Measured on the running VM** (warm Gradle daemon; `save-to-visible` runs from the file's mtime
to the relaunched activity's first frame as reported by `am start -W`):

| Edit | build | install | launch | save-to-visible |
|---|---|---|---|---|
| `dev.xml` string (resource) | 768 ms | 282 ms | 652 ms | 2213 ms |
| `MainActivity.kt` (Kotlin code) | 859 ms | 314 ms | 687 ms | 2198 ms |
| revert of both | 466 ms | 101 ms | 277 ms | 1605 ms |

The first build in a new Gradle daemon is much slower: about 3 minutes when dependencies were
downloaded, and tens of seconds when they were cached.

## Verification record (2026-12-05)

| Check | Command | Result |
|---|---|---|
| Debug APK | `tools/pf-android build` | `app/build/outputs/apk/debug/app-debug.apk`, 2.7 MB, SHA-256 `43895e849ede5c8a71c23d3cf109298153c145a7e6e390829541ddd9b042261a` (matches the installed `base.apk` on the guest) |
| Unit tests | `tools/pf-android check` (`testDebugUnitTest`) | 59 passed, 0 failed (the 55 existing core tests plus 4 `FeedStatusTest`) |
| Lint | `tools/pf-android check` (`lintDebug`, `abortOnError`) | No issues found |
| Existing JVM suite | `./run-jvm-tests.sh` | OK (55 tests) |
| Rust | `cargo fmt --all -- --check`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0; 70 passed, 0 failed; exit 0 |
| Boot | `getprop sys.boot_completed` | 1 |
| Install | `adb install -r`, `pm path`, `dumpsys package` | installed, `versionCode=1 minSdk=30 targetSdk=37`, flags `DEBUGGABLE HAS_CODE` |
| Launch | `am start -W`, `dumpsys window` | `Status: ok`; `mCurrentFocus` is `dev.packetflow.feed/.MainActivity`; logcat shows `rendered api=37 abi=arm64-v8a vpnDeclared=false tunnel=STOPPED` |
| Crash check | `logcat -b crash`, AndroidRuntime/FATAL filter | empty |
| Force-stop/relaunch | `am force-stop`, then `pidof` (empty), then `launch` | new pid, activity focused |
| VM restart persistence | `cvd stop` + container removal + `pf-android up`; later `pf-android down` + `up` | guest uptime 9-15 s (a real reboot); package kept with its original `firstInstallTime` 23:20:25 UTC |
| Setup idempotence | `tools/pf-android setup` on the provisioned host | all checksums verified, `setup complete` |

Screenshots of the guest, taken with `adb exec-out screencap` (no accounts are on the device), are
kept outside Git in `$PF_MOBILE_DEV/evidence/`:
`01-installed-app-first-launch.png`, `02-installed-app-after-vm-restart.png`,
`03-reload-resource-edit.png`, `04-reload-kotlin-edit.png`, `05-app-after-down-up-cycle.png`.

## Limitations and unverified items

- **Browser display not verified by the agent.** The WebRTC operator answers on
  `https://127.0.0.1:11443/` (the device list and `client.html` return 200), but Chrome stops at the
  self-signed certificate warning. Accepting it is the user's decision, and the stream was not
  viewed. Screenshots through adb work.
- **First-time `setup` from an empty directory has not been re-run end to end.** The initial
  install ran the same commands step by step; `setup` was then re-run idempotently against the
  result. The JDK, Gradle, cmdline-tools, aapt2 and Debian packages are checksum-pinned. The Debian
  `InRelease` signature was not GPG-verified: the image has no `gpgv`, so the chain is SHA-256
  over HTTPS only.
- aapt2 runs under qemu-user emulation (correct and fast enough for this app, but not native), and
  is configured through an AGP option that AGP labels experimental.
- cmdline-tools 20.0 is not the newest release, for the reason given in the toolchain table.
  sdkmanager prints a harmless "SDK XML version 4" warning because AGP's newer sdklib wrote the
  platform-tools metadata.
- No instrumented (on-device) tests yet; on-device checks are the adb smoke checks above. Release
  builds are unsigned and unverified.
- `cvd fetch` prints Google's Terms of Service and Privacy Policy notice for the virtual device.
  `--report_anonymous_usage_stats=n` is passed on create and start.

## Licenses and notices

Android SDK packages were installed under the Android Software Development Kit License Agreement,
accepted through sdkmanager (`$PF_MOBILE_DEV/sdk/licenses/android-sdk-license`). AOSP guest images
and the Cuttlefish host tools are Apache-2.0 (AOSP images also contain components under their own
licenses). Temurin is GPL-2.0 with the Classpath Exception, and Gradle and AGP are Apache-2.0.
glibc (LGPL-2.1+) and libgcc (GPL-3.0 with the GCC Runtime Library Exception) are used unmodified
in the local sysroot. None of these binaries are redistributed by this repository; only the Gradle
wrapper jar (Apache-2.0) is committed, as Gradle generates it.

## Ownership

Recorded in the h1 ledger as `pf-android-devvm`. It owns the Gradle files, `gradle/**`, `tools/**`,
the manifest, `res/**`, `MainActivity.kt`, `ui/**`, the debug source set, `FeedStatusTest`, this
guide and the Android sections of the README and architecture notes. The `net/**` and `vpn/**`
core stays read-only apart from the recorded one-line fix to `PacketFlowVpnService.kt`. Rust crates,
`Cargo.lock`, iOS, Host and design files were not touched.
