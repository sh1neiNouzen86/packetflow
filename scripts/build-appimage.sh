#!/bin/sh
set -eu
# PacketFlow Host: reproducible Linux x86_64 AppImage builder (M6).
# Fail-closed: Linux x86_64 only, release binary built with --locked,
# appimagetool required in PATH (or APPIMAGETOOL). Never relabels an
# arm64/aarch64 binary as x86_64. No system installs, no downloads.
SCRIPT_DIR=$(CDPATH= cd -- $(dirname -- $0) && pwd)
ROOT=$(dirname ${SCRIPT_DIR})
OUT_DIR=${ROOT}/packaging/linux/out
TEMPLATE_DIR=${ROOT}/packaging/linux/appimage
STAGE=${OUT_DIR}/AppDir
SKIP_BUILD=0
DRY_RUN=0
CHECK_ONLY=0
NO_SMOKE=0
APPIMAGETOOL=${APPIMAGETOOL:-appimagetool}
usage() {
cat <<'EOF'
Usage: build-appimage.sh [--skip-build] [--dry-run] [--check-only] [--no-smoke]
  --skip-build  reuse target/release/packetflow-host (arch still verified)
  --dry-run     stage AppDir and validate, do not invoke appimagetool
  --check-only  prerequisite checks only, build nothing
  --no-smoke    skip running the built AppImage once
Env: APPIMAGETOOL (default appimagetool), SOURCE_DATE_EPOCH (default: Cargo.lock mtime)
EOF
}
while [ "$#" -gt 0 ]; do
case $1 in
--help|-h) usage; exit 0;;
--skip-build) SKIP_BUILD=1;;
--dry-run) DRY_RUN=1;;
--check-only) CHECK_ONLY=1;;
--no-smoke) NO_SMOKE=1;;
*) echo Unknown option: $1; usage; exit 2;;
esac
shift
done
[ "$(uname -s)" = Linux ] || { echo BLOCKED: AppImage build requires Linux, this host is $(uname -s); exit 2; }
[ "$(uname -m)" = x86_64 ] || { echo BLOCKED: AppImage is x86_64 only, this host is $(uname -m). Do not label an arm64 binary x86_64 - run on an x86_64 host; exit 2; }
for cmd in cargo file sha256sum cp find touch; do command -v ${cmd} >/dev/null 2>&1 || { echo BLOCKED: missing required command: ${cmd}; exit 2; }; done
[ "${DRY_RUN}" -eq 0 ] && [ "${CHECK_ONLY}" -eq 0 ] && { command -v ${APPIMAGETOOL} >/dev/null 2>&1 || { echo BLOCKED: appimagetool not found in PATH. Set APPIMAGETOOL to its path - this script does not download or install it; exit 2; }; }
VERSION=$(grep -m1 '^version' ${ROOT}/Cargo.toml | awk '{print $3}')
VERSION=${VERSION#?}
VERSION=${VERSION%?}
[ -n "${VERSION}" ] || { echo BLOCKED: could not read workspace version from Cargo.toml; exit 2; }
if [ -z "${SOURCE_DATE_EPOCH:-}" ]; then SOURCE_DATE_EPOCH=$(stat -c %Y ${ROOT}/Cargo.lock); fi
export SOURCE_DATE_EPOCH
echo AppImage: version ${VERSION}, SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH}
if [ "${CHECK_ONLY}" -eq 1 ]; then echo OK: prerequisites present for x86_64 AppImage build; exit 0; fi
BIN=${ROOT}/target/release/packetflow-host
if [ "${SKIP_BUILD}" -eq 0 ]; then cargo build --locked --release -p packetflow-host; fi
[ -x "${BIN}" ] || { echo BLOCKED: release binary missing: ${BIN}; exit 2; }
file ${BIN} | grep -q x86-64 || { echo BLOCKED: release binary is not x86_64:; file ${BIN}; exit 2; }
${ROOT}/scripts/verify-licenses.sh || { echo BLOCKED: license verification failed - see above; exit 2; }
rm -rf ${STAGE}
mkdir -p ${STAGE}/usr/bin ${STAGE}/usr/share/applications ${STAGE}/usr/share/icons/hicolor/scalable/apps ${STAGE}/usr/share/doc/packetflow-host
cp ${BIN} ${STAGE}/usr/bin/packetflow-host
cp ${TEMPLATE_DIR}/AppRun ${STAGE}/AppRun
cp ${TEMPLATE_DIR}/packetflow-host.desktop ${STAGE}/packetflow-host.desktop
cp ${TEMPLATE_DIR}/packetflow-host.desktop ${STAGE}/usr/share/applications/packetflow-host.desktop
cp ${TEMPLATE_DIR}/packetflow-host.svg ${STAGE}/packetflow-host.svg
cp ${TEMPLATE_DIR}/packetflow-host.svg ${STAGE}/usr/share/icons/hicolor/scalable/apps/packetflow-host.svg
sed -i s/@VERSION@/${VERSION}/g ${STAGE}/packetflow-host.desktop ${STAGE}/usr/share/applications/packetflow-host.desktop
cp ${ROOT}/LICENSE ${STAGE}/usr/share/doc/packetflow-host/LICENSE
cp ${ROOT}/README.md ${STAGE}/usr/share/doc/packetflow-host/README.md
cp ${ROOT}/docs/dependency-notices.md ${STAGE}/usr/share/doc/packetflow-host/dependency-notices.md
cp -r ${ROOT}/licenses ${STAGE}/usr/share/doc/packetflow-host/licenses
chmod +x ${STAGE}/AppRun ${STAGE}/usr/bin/packetflow-host
find ${STAGE} -exec touch -h -d @${SOURCE_DATE_EPOCH} {} +
echo Staged AppDir: ${STAGE}
find ${STAGE} -type f | sort
if [ "${DRY_RUN}" -eq 1 ]; then echo OK: dry run staged and validated AppDir, no AppImage produced; exit 0; fi
OUT=${OUT_DIR}/PacketFlow-Host-${VERSION}-x86_64.AppImage
rm -f ${OUT} ${OUT}.sha256
ARCH=x86_64 ${APPIMAGETOOL} --no-appstream ${STAGE} ${OUT}
[ -f "${OUT}" ] || { echo BLOCKED: appimagetool did not produce ${OUT}; exit 2; }
file ${OUT} | grep -q x86-64 || { echo BLOCKED: AppImage is not x86_64:; file ${OUT}; exit 2; }
sha256sum ${OUT} > ${OUT}.sha256
cat ${OUT}.sha256
if [ "${NO_SMOKE}" -eq 0 ]; then
SMOKE_OUT=$(mktemp)
${OUT} --appimage-extract-and-run > ${SMOKE_OUT} 2>&1 || { echo BLOCKED: AppImage smoke run failed:; cat ${SMOKE_OUT}; exit 2; }
grep -q 'foundation only' ${SMOKE_OUT} || { echo BLOCKED: AppImage smoke output unexpected:; cat ${SMOKE_OUT}; exit 2; }
rm -f ${SMOKE_OUT}
echo OK: AppImage smoke run printed the expected foundation-only line
fi
echo OK: ${OUT}
