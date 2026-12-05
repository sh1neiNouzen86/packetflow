#!/bin/sh
# macOS signing + notarization gate for PacketFlow Host (M6).
# Fail-closed: macOS only, requires Xcode tools, a Developer ID identity
# in the keychain and a notarytool keychain profile. Credentials are never
# passed as arguments or environment passwords; use a keychain profile.
# This script signs and notarizes nothing without those, and never claims
# notarization without xcrun notarytool + stapler evidence.
# Usage: macos-sign-notarize.sh [--check-only] [--sign] [--notarize]
# Env: PACKETFLOW_MACOS_APP, PACKETFLOW_SIGN_IDENTITY,
#      PACKETFLOW_NOTARY_PROFILE, PACKETFLOW_TEAM_ID (optional),
#      PACKETFLOW_ENTITLEMENTS (optional path)
set -eu
SCRIPT_DIR=$(CDPATH= cd -- $(dirname -- $0) && pwd)
ROOT=$(dirname ${SCRIPT_DIR})
MODE=check
APP=${PACKETFLOW_MACOS_APP:-}
IDENTITY=${PACKETFLOW_SIGN_IDENTITY:-}
PROFILE=${PACKETFLOW_NOTARY_PROFILE:-}
while [ "$#" -gt 0 ]; do
case $1 in
--help|-h) echo Usage: macos-sign-notarize.sh '[--check-only] [--sign] [--notarize]'; echo Env: PACKETFLOW_MACOS_APP PACKETFLOW_SIGN_IDENTITY PACKETFLOW_NOTARY_PROFILE; exit 0;;
--check-only) MODE=check;;
--sign) MODE=sign;;
--notarize) MODE=notarize;;
*) echo Unknown option: $1; exit 2;;
esac
shift
done
[ -n "${PACKETFLOW_APPLE_ID_PASSWORD:-}" ] && { echo BLOCKED: refusing to use an Apple ID password from the environment - use a notarytool keychain profile instead; exit 2; }
[ "$(uname -s)" = Darwin ] || { echo BLOCKED: macOS signing requires macOS, this host is $(uname -s). No signing or notarization was performed or claimed.; exit 2; }
for cmd in xcrun codesign spctl ditto security; do command -v ${cmd} >/dev/null 2>&1 || { echo BLOCKED: missing required command: ${cmd}; exit 2; }; done
[ -n "${APP}" ] || { echo BLOCKED: set PACKETFLOW_MACOS_APP to the .app bundle path.; exit 2; }
[ -d "${APP}" ] || { echo BLOCKED: app bundle not found: ${APP}; exit 2; }
[ -n "${IDENTITY}" ] || { echo BLOCKED: set PACKETFLOW_SIGN_IDENTITY, for example Developer ID Application: Name '(TEAMID)'.; exit 2; }
IDENTITIES=$(security find-identity -v -p codesigning)
case "${IDENTITIES}" in
*"${IDENTITY}"*) :;;
*) echo BLOCKED: signing identity not found in keychain: ${IDENTITY}; exit 2;;
esac
echo OK: signing identity present in keychain: ${IDENTITY}
if [ "${MODE}" = check ]; then echo OK: macOS signing prerequisites present; nothing signed.; exit 0; fi
ENT_PATH=${PACKETFLOW_ENTITLEMENTS:-}
if [ -n "${ENT_PATH}" ]; then [ -f "${ENT_PATH}" ] || { echo BLOCKED: entitlements file not found: ${ENT_PATH}; exit 2; }; fi
codesign --verify --deep --strict ${APP} 2>/dev/null || echo NOTE: app not yet signed, proceeding to sign.
if [ -n "${ENT_PATH}" ]; then codesign --sign "${IDENTITY}" --options runtime --timestamp --force --deep --entitlements "${ENT_PATH}" "${APP}"; else codesign --sign "${IDENTITY}" --options runtime --timestamp --force --deep "${APP}"; fi
codesign --verify --deep --strict --verbose=2 ${APP}
spctl --assess --type execute -vv ${APP} || { echo BLOCKED: Gatekeeper assessment failed for ${APP}; exit 2; }
echo OK: signed and Gatekeeper-assessed: ${APP}
if [ "${MODE}" = sign ]; then echo OK: signed only; notarization not run.; exit 0; fi
[ -n "${PROFILE}" ] || { echo BLOCKED: set PACKETFLOW_NOTARY_PROFILE to a notarytool keychain profile for notarization.; exit 2; }
ZIP=${TMPDIR:-/tmp}/packetflow-host-notarize.zip
rm -f ${ZIP}
ditto -c -k --keepParent ${APP} ${ZIP}
xcrun notarytool submit ${ZIP} --keychain-profile ${PROFILE} --wait
xcrun stapler staple ${APP}
xcrun stapler validate ${APP}
rm -f ${ZIP}
echo OK: notarized and stapled: ${APP}
