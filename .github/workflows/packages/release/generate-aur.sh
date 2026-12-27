#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Generate the AUR PKGBUILD and .SRCINFO".
# The AUR package is `tessera-tiling-bin`: it installs the portable Linux tarballs of the
# release and the release's systemd unit; nothing is built from source.
set -euo pipefail
shopt -s globstar nullglob
checksum() {
  local files=("$@")
  if [ "${#files[@]}" -ne 1 ]; then
    echo "expected exactly one file, found ${#files[@]}: $*" >&2
    exit 1
  fi
  sha256sum "${files[0]}" | cut -d' ' -f1
}
# The artifacts and the release tag carry the semver (0.1.0-alpha.1); pkgver may not hold a
# hyphen, so the PKGBUILD spells a prerelease 0.1.0_alpha.1.
pkgver=${RELEASE_VERSION//-/_}
unit_sha=$(checksum crates/tessera-app/data/tessera.service)
x86_sha=$(checksum artifacts/**/tessera-"${RELEASE_VERSION}"-linux-x86_64.tar.gz)
arm_sha=$(checksum artifacts/**/tessera-"${RELEASE_VERSION}"-linux-aarch64.tar.gz)
recipe=.github/workflows/packages/arch/PKGBUILD.bin
mkdir -p aur-package
for marker in sha256sums sha256sums_x86_64 sha256sums_aarch64; do
  grep -q "^${marker}=('SKIP')" "${recipe}"
done
# semantic-release bumps no file, so the recipe's pkgver is set here from the release version.
sed -e "s/^pkgver=.*/pkgver=${pkgver}/" \
  -e "s/^sha256sums=('SKIP')/sha256sums=('${unit_sha}')/" \
  -e "s/^sha256sums_x86_64=('SKIP')/sha256sums_x86_64=('${x86_sha}')/" \
  -e "s/^sha256sums_aarch64=('SKIP')/sha256sums_aarch64=('${arm_sha}')/" \
  "${recipe}" > aur-package/PKGBUILD
cp crates/tessera-app/data/tessera.service aur-package/tessera.service
grep -qx "pkgver=${pkgver}" aur-package/PKGBUILD
image=$(sed -n 's/^FROM //p' .github/workflows/containers/base-archlinux/Containerfile)
chmod 777 aur-package
docker run --rm -v "${PWD}/aur-package:/pkg" "${image}" bash -euc '
  useradd -m builder
  su builder -c "cd /pkg && makepkg --printsrcinfo > .SRCINFO"'
grep -Fqx $'\tpkgver = '"${pkgver}" aur-package/.SRCINFO
release_url="https://github.com/tessera-tiling/tessera-tiling/releases/download/${RELEASE_VERSION}"
for arch in x86_64 aarch64; do
  tarball="tessera-${RELEASE_VERSION}-linux-${arch}.tar.gz"
  grep -Fqx $'\tsource_'"${arch} = ${tarball}::${release_url}/${tarball}" aur-package/.SRCINFO
done
grep -Fqx $'\tsha256sums = '"${unit_sha}" aur-package/.SRCINFO
grep -Fqx $'\tsha256sums_x86_64 = '"${x86_sha}" aur-package/.SRCINFO
grep -Fqx $'\tsha256sums_aarch64 = '"${arm_sha}" aur-package/.SRCINFO
grep -Fqx 'pkgbase = tessera-tiling-bin' aur-package/.SRCINFO
python3 "$(dirname "$0")/../check-package-licence.py" official aur aur-package/.SRCINFO
