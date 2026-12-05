# PacketFlow distribution (M6)

## Status: tooling only, not a release

M6 delivers reproducible packaging tooling and gates. It does **not** deliver a releasable build:

- No AppImage artifact exists yet. The build host used for this work is Linux aarch64, and `scripts/build-appimage.sh` correctly refuses to produce an x86_64 AppImage there. `appimagetool` is not installed on that host.
- No macOS build has been signed or notarized. No Apple credentials exist in this repo, and the signing script refuses to run off macOS.
- No TestFlight build has been uploaded. M2 (physical-iPhone forwarding proof) is still pending, and the TN3120 policy review record does not exist yet.
- The Host binary itself is a foundation scaffold: `apps/host/src/main.rs` prints `PacketFlow Host: foundation only; GPUI application not implemented yet.` Packaging it now would ship a stub, so the AppImage is a packaging pipeline, not a product release.

Do not claim a signed, notarized, TestFlight, or x86_64 artifact exists until the scripts below have actually run on the right host and their evidence is recorded.

## Deliverables

| Item | Path |
| --- | --- |
| Linux AppImage builder | `scripts/build-appimage.sh` |
| License verification | `scripts/verify-licenses.sh` |
| macOS sign + notarize | `scripts/macos-sign-notarize.sh` |
| iOS TestFlight/policy gate | `scripts/ios-testflight-gate.sh` |
| AppImage templates | `packaging/linux/appimage/` (AppRun, desktop file, SVG icon) |
| License notices | `docs/dependency-notices.md`, `licenses/` |

## Linux x86_64 AppImage

Prerequisites (all fail-closed, no downloads, no system installs):

- Linux x86_64 host. The script exits `BLOCKED` on any other architecture and never relabels an arm64/aarch64 binary as x86_64.
- `cargo`, `file`, `sha256sum`, and `appimagetool` in PATH (or `APPIMAGETOOL` set to its path).
- A release binary built with `cargo build --locked --release -p packetflow-host`.

Build:

```sh
scripts/build-appimage.sh --check-only   # prerequisites only
scripts/build-appimage.sh                # full build + smoke run
scripts/build-appimage.sh --dry-run      # stage AppDir, no AppImage produced
```

Output: `packaging/linux/out/PacketFlow-Host-<version>-x86_64.AppImage` plus a `.sha256` sidecar. The script verifies the release binary is ELF x86-64 before staging, verifies the AppImage is x86-64 after building, and smoke-runs it once with `--appimage-extract-and-run`, expecting the foundation-only line from the current scaffold binary.

Reproducibility: the build uses `--locked`, stages a fixed AppDir layout, and pins staged file timestamps to `SOURCE_DATE_EPOCH` (default: mtime of `Cargo.lock`). The AppImage filename carries the workspace version from `Cargo.toml`.

What is inside the AppImage: the Host binary, `LICENSE`, `README.md`, `docs/dependency-notices.md`, and a copy of `licenses/` (one directory per Cargo.lock registry package). What is **not** inside: no TShark/dumpcap executable, no bundled system libraries beyond what the binary itself links; the binary is dynamically linked to the host libc, so the AppImage is portable across x86_64 Linux systems only to the extent that libc interface is compatible. Record the build host distro and libc version with any published artifact.

## macOS signing and notarization

Prerequisites: a Mac with Xcode command-line tools, a Developer ID Application identity in the login keychain, and a `notarytool` keychain profile. No Apple ID password is accepted anywhere; the script refuses if one is present in the environment.

```sh
PACKETFLOW_MACOS_APP=/path/to/PacketFlow\ Host.app \
  PACKETFLOW_SIGN_IDENTITY='Developer ID Application: Name (TEAMID)' \
  scripts/macos-sign-notarize.sh --check-only
PACKETFLOW_MACOS_APP=/path/to/PacketFlow\ Host.app \
  PACKETFLOW_SIGN_IDENTITY='Developer ID Application: Name (TEAMID)' \
  PACKETFLOW_NOTARY_PROFILE=packetflow-notary \
  scripts/macos-sign-notarize.sh --notarize
```

`--sign` signs with `--options runtime --timestamp` and runs a Gatekeeper assessment (`spctl --assess`). `--notarize` additionally submits with `notarytool submit --wait`, then staples and validates with `stapler`. The script signs nothing on Linux and claims nothing without `notarytool` + `stapler` evidence. There is no macOS `.app` bundle in this repo yet (Host UI is a scaffold), so no signing has been performed.

## iOS TestFlight and App Store policy gate

The gate script archives or uploads nothing by default. It checks, and fails closed on any failure:

1. **M2 evidence**: physical-iPhone forwarding proof recorded (`docs/milestones.md` marks M2 accepted, or `PACKETFLOW_M2_EVIDENCE` points at an evidence file). M2 is pending, so this gate currently fails.
2. **TN3120 policy review**: a review record at `docs/policy-review-tn3120.md` (or `PACKETFLOW_POLICY_REVIEW`). Apple TN3120 lists proxying traffic claimed by a packet tunnel through another interface among unsupported uses; its expected model sends claimed packets through a tunnel to a remote network. The selected smoltcp + local forwarding design appears to overlap that guidance (engineering inference, not proof of rejection), so Apple technical/policy clarification and physical-device validation are required before any distribution claim. This file does not exist yet, so this gate currently fails.
3. **Project + entitlements**: `apps/feed-ios/project.yml` and both entitlements files (`Sources/App/PacketFlow.entitlements`, `Sources/Extension/PacketTunnel.entitlements`) present.
4. **For `--archive` / `--upload` only**: macOS + Xcode present, and for upload App Store Connect API key material (`PACKETFLOW_ASC_KEY_ID`, `PACKETFLOW_ASC_ISSUER_ID`, `PACKETFLOW_ASC_KEY_PATH` to a `.p8` key).

```sh
scripts/ios-testflight-gate.sh --check-only
scripts/ios-testflight-gate.sh --archive   # gates only; archive step is manual, see below
```

Even with gates passing, the Xcode archive and the upload are manual steps: archive from `apps/feed-ios` with the verified scheme, export the IPA, upload with `xcrun altool` using the API key, and record the TestFlight build number as evidence. External TestFlight testing additionally requires App Review. No upload has been performed.

## License notices

`licenses/` mirrors the registry packages in `Cargo.lock` (76 directories at last check, 90 packages in the lockfile including workspace members). Run `scripts/verify-licenses.sh` before any packaging run; the AppImage builder runs it automatically and aborts on failure. Known exceptions with no root license file in the registry archive are `r-efi` and `rsqlite-vfs`; review their upstream license location before a binary release. The project MIT license does not relicense dependencies. No TShark/dumpcap executable is bundled; a future managed distribution of it requires GPL notices and corresponding-source obligations, version checks, and platform permissions. Android JVM test-only dependencies are not shipped (see `docs/dependency-notices.md`).

## Verification checklist

| Check | Expected on the right host | Observed 2026-12-05 on the aarch64 Linux dev host |
| --- | --- | --- |
| `scripts/verify-licenses.sh` | `OK: license verification passed` | to be recorded in `release.status` |
| `scripts/build-appimage.sh --check-only` | `OK: prerequisites present` on Linux x86_64 with appimagetool | `BLOCKED`: host is aarch64, appimagetool absent |
| `scripts/macos-sign-notarize.sh --check-only` | `OK` on a Mac with identity + tools | `BLOCKED`: host is Linux |
| `scripts/ios-testflight-gate.sh --check-only` | `OK` once M2 + TN3120 gates pass | `FAIL`: M2 pending, TN3120 record missing, no Xcode |
| `sh -n scripts/*.sh` | no syntax errors | to be recorded in `release.status` |

## Platform limits recorded

- Linux AppImage: x86_64 only; no arm64 artifact is ever labelled x86_64.
- macOS: signing/notarization require a Mac, Developer ID, and notary profile; nothing here substitutes for them.
- iOS: TestFlight requires M2 evidence, TN3120 clarification, Xcode, and App Store Connect credentials; the gate script uploads nothing on its own.
- Host: GPUI application UI is not implemented; the packaged binary is a foundation scaffold until the Host UI lands.
