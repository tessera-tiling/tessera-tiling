#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Assert every packaged binary reports the version that was built".
set -euo pipefail
shopt -s globstar nullglob
# A stale embedded version must fail here instead of reaching a
# published artifact. The binary comes out of the published .deb/.rpm,
# so what users install is what gets checked.
packages=(artifacts/**/*_"${DEB_ARCH}".deb artifacts/**/*."${RPM_ARCH}".rpm)
if [ "${#packages[@]}" -eq 0 ]; then
  echo "no .deb or .rpm found in the build artifacts" >&2
  exit 1
fi
checked=0
for package in "${packages[@]}"; do
  root="$(mktemp -d)"
  case "${package}" in
    *.deb) dpkg-deb -x "${package}" "${root}" ;;
    *.rpm) (cd "${root}" && rpm2cpio "${GITHUB_WORKSPACE}/${package}" | cpio -idm --quiet) ;;
  esac
  # Only the package that ships /usr/bin/tessera is run.
  [ -f "${root}/usr/bin/tessera" ] || continue
  bash .github/workflows/packages/check-edition.sh official "${root}/usr/bin/tessera"
  reported_version="$("${root}/usr/bin/tessera" --version | awk '{print $NF}')"
  test "${reported_version}" = "${RELEASE_VERSION}" || {
    echo "${package} reports ${reported_version}, expected ${RELEASE_VERSION}" >&2
    exit 1
  }
  echo "ok ${package} reports ${reported_version}"
  checked=$((checked + 1))
done
if [ "${checked}" -eq 0 ]; then
  echo "no package ships /usr/bin/tessera" >&2
  exit 1
fi
