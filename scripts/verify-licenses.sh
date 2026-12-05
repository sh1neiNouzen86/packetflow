#!/bin/sh
# Verify Cargo.lock registry packages have license notices under licenses/.
# FAIL: missing licenses/<name>-<version>/ dir, or no license-like file in it.
# WARN (does not fail): package absent from docs/dependency-notices.md,
# or a listed exception with no root license file (see EXCEPTIONS below).
# Usage: verify-licenses.sh [--lockfile PATH] [--licenses-dir PATH] [--notices PATH]
set -eu
SCRIPT_DIR=$(CDPATH= cd -- $(dirname -- $0) && pwd)
ROOT=$(dirname ${SCRIPT_DIR})
LOCK=${ROOT}/Cargo.lock
LIC_DIR=${ROOT}/licenses
NOTICES=${ROOT}/docs/dependency-notices.md
while [ "$#" -gt 0 ]; do
case $1 in
--help|-h) echo Usage: verify-licenses.sh '[--lockfile PATH] [--licenses-dir PATH] [--notices PATH]'; exit 0;;
--lockfile) LOCK=$2; shift;;
--licenses-dir) LIC_DIR=$2; shift;;
--notices) NOTICES=$2; shift;;
*) echo Unknown option: $1; exit 2;;
esac
shift
done
[ -f "${LOCK}" ] || { echo BLOCKED: lockfile missing: ${LOCK}; exit 2; }
[ -d "${LIC_DIR}" ] || { echo BLOCKED: licenses dir missing: ${LIC_DIR}; exit 2; }
[ -f "${NOTICES}" ] || { echo BLOCKED: notices file missing: ${NOTICES}; exit 2; }
TMP=$(mktemp -d)
awk '/^\[\[package\]\]/ { if (n != "" && v != "" && s) print n "-" v; n=""; v=""; s=0; next } /^name = / { n=substr($3,2,length($3)-2) } /^version = / { v=substr($3,2,length($3)-2) } /^source = / { s=1 } END { if (n != "" && v != "" && s) print n "-" v }' ${LOCK} | sort -u > ${TMP}/packages.txt
TOTAL=$(wc -l < ${TMP}/packages.txt)
FAIL=0
WARN=0
while read -r pkg; do
[ -n "${pkg}" ] || continue
DIR=${LIC_DIR}/${pkg}
if [ ! -d "${DIR}" ]; then
case ${pkg} in
r-efi-*|rsqlite-vfs-*) echo WARN: no licenses dir for ${pkg}, listed exception in docs/dependency-notices.md; WARN=$((WARN+1));;
*) echo FAIL: no licenses dir for ${pkg}; FAIL=$((FAIL+1));;
esac
continue
fi
FOUND=0
for f in ${DIR}/*; do
[ -e "${f}" ] || continue
case ${f} in
*LICENSE*|*LICENCE*|*license*|*NOTICE*|*COPYING*|*COPYRIGHT*) FOUND=1;;
esac
done
if [ "${FOUND}" -eq 0 ]; then
case ${pkg} in
r-efi-*|rsqlite-vfs-*) echo WARN: ${pkg} has no root license file, listed exception in docs/dependency-notices.md; WARN=$((WARN+1));;
*) echo FAIL: no license-like file in ${DIR}; FAIL=$((FAIL+1));;
esac
fi
NAME=$(printf '%s' "${pkg}" | sed 's/-[0-9.]*$//')
if ! grep -F -q "${NAME}" "${NOTICES}"; then echo WARN: ${pkg} not mentioned in docs/dependency-notices.md; WARN=$((WARN+1)); fi
done < ${TMP}/packages.txt
rm -rf ${TMP}
echo Checked ${TOTAL} registry packages from Cargo.lock, FAIL=${FAIL}, WARN=${WARN}
if [ "${FAIL}" -gt 0 ]; then echo BLOCKED: license verification failed; exit 1; fi
echo OK: license verification passed
