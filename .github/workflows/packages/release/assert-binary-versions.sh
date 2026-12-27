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
here=$(cd "$(dirname "$0")" && pwd)
checked=0
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for package in "${packages[@]}"; do
  root=$(mktemp -d "$work/native.XXXXXX")
  case "${package}" in
    *.deb) kind=deb; dpkg-deb -x "${package}" "${root}" ;;
    *.rpm) kind=rpm; (cd "${root}" && rpm2cpio "${GITHUB_WORKSPACE}/${package}" | cpio -idm --quiet) ;;
  esac
  python3 "$here/../check-package-licence.py" official "$kind" "$package" "$root"
  bash "$here/check-test-doubles.sh" "$root"
  # Only the package that ships /usr/bin/tessera is run.
  [ -f "${root}/usr/bin/tessera" ] || continue
  bash "$here/check-notices.sh" "$root/usr/share/licenses/tessera"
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

# Extract the architecture-specific bundles on the matching read-only runner.
for artifact in artifacts/**/*-windows-"$RPM_ARCH".zip; do
  python3 "$here/../check-package-licence.py" official windows-zip "$artifact"
done
for artifact in artifacts/**/*-linux-"$RPM_ARCH".tar.gz; do
  python3 "$here/../check-package-licence.py" official linux-tar "$artifact"
done
for artifact in artifacts/**/*-windows-"$RPM_ARCH".msi; do
  msi=$(mktemp -d "$work/msi.XXXXXX")
  msiextract -C "$msi" "$artifact" >/dev/null
  program=$(find "$msi" -name tessera.exe -print -quit)
  test -n "$program"
  python3 "$here/../check-package-licence.py" official msi "$artifact" "${program%/*}"
  bash "$here/check-notices.sh" "${program%/*}"
  bash "$here/check-test-doubles.sh" "$msi"
done
for artifact in artifacts/**/*-linux-"$RPM_ARCH".AppImage; do
  image=$PWD/$artifact
  chmod +x "$image"
  (cd "$work" && "$image" --appimage-extract >/dev/null)
  python3 "$here/../check-package-licence.py" official appimage "$artifact" "$work/squashfs-root"
  bash "$here/check-notices.sh" "$work/squashfs-root/usr/share/licenses/tessera"
  bash "$here/check-test-doubles.sh" "$work/squashfs-root"
done
for artifact in artifacts/**/*-linux-"$RPM_ARCH".flatpak; do
  repo=$work/repo
  ostree init --repo="$repo" --mode=archive-z2
  flatpak build-import-bundle "$repo" "$artifact"
  ostree checkout --user-mode --repo="$repo" --subpath=/files \
    "$(ostree refs --repo="$repo" | grep '^app/')" "$work/flatpak"
  python3 "$here/../check-package-licence.py" official flatpak "$artifact" "$work/flatpak"
  bash "$here/check-notices.sh" "$work/flatpak/share/licenses/tessera"
  bash "$here/check-test-doubles.sh" "$work/flatpak"
done
