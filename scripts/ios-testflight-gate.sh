#!/bin/sh
# iOS TestFlight / App Store policy gate for PacketFlow Feed (M6).
# Fail-closed checklist: nothing is archived or uploaded unless every
# gate passes. Default mode is --check-only and performs no upload.
# Hard gates: M2 physical-iPhone evidence, TN3120 policy review record,
# Xcode project + entitlements present, and (for --archive/--upload)
# macOS + Xcode + App Store Connect API key material.
# Usage: ios-testflight-gate.sh [--check-only] [--archive] [--upload]
# Env: PACKETFLOW_M2_EVIDENCE (file), PACKETFLOW_POLICY_REVIEW (file),
#      PACKETFLOW_ASC_KEY_ID, PACKETFLOW_ASC_ISSUER_ID, PACKETFLOW_ASC_KEY_PATH
set -eu
SCRIPT_DIR=$(CDPATH= cd -- $(dirname -- $0) && pwd)
ROOT=$(dirname ${SCRIPT_DIR})
MODE=check
while [ "$#" -gt 0 ]; do
case $1 in
--help|-h) echo Usage: ios-testflight-gate.sh '[--check-only] [--archive] [--upload]'; exit 0;;
--check-only) MODE=check;;
--archive) MODE=archive;;
--upload) MODE=upload;;
*) echo Unknown option: $1; exit 2;;
esac
shift
done
FAIL=0
gate() {
if [ "$1" -eq 1 ]; then echo PASS: "$2"; else echo FAIL: "$2"; FAIL=$((FAIL+1)); fi
}
M2_OK=0
if grep -qi 'M2.*accepted' ${ROOT}/docs/milestones.md 2>/dev/null; then M2_OK=1; fi
if [ -n "${PACKETFLOW_M2_EVIDENCE:-}" ] && [ -f "${PACKETFLOW_M2_EVIDENCE:-}" ]; then M2_OK=1; fi
gate "${M2_OK}" 'M2 physical-iPhone forwarding evidence recorded (docs/milestones.md accepted, or PACKETFLOW_M2_EVIDENCE file)'
REVIEW=${PACKETFLOW_POLICY_REVIEW:-${ROOT}/docs/policy-review-tn3120.md}
if [ -f "${REVIEW}" ]; then gate 1 'TN3120 policy review record present'; else gate 0 'TN3120 policy review record missing; Apple TN3120 lists proxying claimed tunnel traffic through another interface as unsupported, clarification required before distribution'; fi
PROJ_OK=0
if [ -f "${ROOT}/apps/feed-ios/project.yml" ] && [ -f "${ROOT}/apps/feed-ios/Sources/App/PacketFlow.entitlements" ] && [ -f "${ROOT}/apps/feed-ios/Sources/Extension/PacketTunnel.entitlements" ]; then PROJ_OK=1; fi
gate "${PROJ_OK}" 'Feed iOS project + app and tunnel entitlements present'
if [ "${MODE}" = check ]; then
if [ "$(uname -s)" = Darwin ]; then command -v xcodebuild >/dev/null 2>&1 && gate 1 'Xcode available on this Mac' || gate 0 'xcodebuild not found on this Mac'; else gate 0 'TestFlight work requires macOS + Xcode; this host cannot archive or upload'; fi
else
[ "$(uname -s)" = Darwin ] || { echo BLOCKED: archive/upload requires macOS + Xcode, this host is $(uname -s).; exit 2; }
command -v xcodebuild >/dev/null 2>&1 || { echo BLOCKED: xcodebuild not found.; exit 2; }
gate 1 'Xcode available on this Mac'
ASC_OK=0
if [ -n "${PACKETFLOW_ASC_KEY_ID:-}" ] && [ -n "${PACKETFLOW_ASC_ISSUER_ID:-}" ] && [ -n "${PACKETFLOW_ASC_KEY_PATH:-}" ] && [ -f "${PACKETFLOW_ASC_KEY_PATH}" ]; then ASC_OK=1; fi
if [ "${MODE}" = upload ]; then gate "${ASC_OK}" 'App Store Connect API key material present (PACKETFLOW_ASC_KEY_ID, PACKETFLOW_ASC_ISSUER_ID, PACKETFLOW_ASC_KEY_PATH)'; fi
fi
if [ "${FAIL}" -gt 0 ]; then echo BLOCKED: ${FAIL} TestFlight gates failed, no archive or upload performed; exit 2; fi
if [ "${MODE}" = check ]; then echo OK: TestFlight gates pass for check-only; no archive or upload performed.; exit 0; fi
echo NOTE: gates pass. Archive/upload commands are intentionally not automated here: run the Xcode archive from apps/feed-ios with the verified scheme, then upload the exported IPA with xcrun altool using the API key above, and record the TestFlight build number as evidence.
echo OK: gates pass for ${MODE}; manual archive/upload step follows docs/distribution.md
