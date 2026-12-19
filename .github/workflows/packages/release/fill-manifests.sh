#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Release step "Fill the Homebrew cask and winget manifests", plus the Flathub manifest.
# Runs after prepare-official-tree.sh: the templates (and arch/PKGBUILD.bin, which generate-aur.sh
# reads next) already carry the official licence.
set -euo pipefail
shopt -s globstar nullglob
sum() {
  local files=("$@")
  if [ "${#files[@]}" -ne 1 ]; then
    echo "expected exactly one file, found ${#files[@]}: $*" >&2
    exit 1
  fi
  sha256sum "${files[0]}" | cut -d' ' -f1
}
dmg_sha=$(sum artifacts/**/tessera-"${RELEASE_VERSION}"-macos-universal.dmg)
x64_sha=$(sum artifacts/**/tessera-"${RELEASE_VERSION}"-windows-x86_64.msi)
arm64_sha=$(sum artifacts/**/tessera-"${RELEASE_VERSION}"-windows-aarch64.msi)
# Flathub extra-data needs the size of each Linux tarball too; the template quotes the size
# marker to stay valid YAML, and the fill drops the quotes so the size is an integer.
linux_x64=(artifacts/**/tessera-"${RELEASE_VERSION}"-linux-x86_64.tar.gz)
linux_arm64=(artifacts/**/tessera-"${RELEASE_VERSION}"-linux-aarch64.tar.gz)
linux_x64_sha=$(sum "${linux_x64[@]}")
linux_arm64_sha=$(sum "${linux_arm64[@]}")
linux_x64_size=$(stat -c %s "${linux_x64[0]}")
linux_arm64_size=$(stat -c %s "${linux_arm64[0]}")
mkdir -p package-manager-manifests/homebrew package-manager-manifests/winget package-manager-manifests/flathub
fill() {
  sed -e "s/@VERSION@/${RELEASE_VERSION}/g" \
    -e "s/@DMG_SHA256@/${dmg_sha}/g" \
    -e "s/@MSI_X64_SHA256@/${x64_sha}/g" \
    -e "s/@MSI_ARM64_SHA256@/${arm64_sha}/g" \
    -e "s/@LINUX_X64_SHA256@/${linux_x64_sha}/g" \
    -e "s/\"@LINUX_X64_SIZE@\"/${linux_x64_size}/g" \
    -e "s/@LINUX_ARM64_SHA256@/${linux_arm64_sha}/g" \
    -e "s/\"@LINUX_ARM64_SIZE@\"/${linux_arm64_size}/g" "$1" > "$2"
}
fill .github/workflows/packages/homebrew/tessera.rb package-manager-manifests/homebrew/tessera.rb
cp .github/workflows/packages/homebrew/README.md package-manager-manifests/homebrew/README.md
fill .github/workflows/packages/flathub/app.tesseratiling.Tessera.yml \
  package-manager-manifests/flathub/app.tesseratiling.Tessera.yml
cp crates/tessera-app/data/app.tesseratiling.Tessera.desktop \
  crates/tessera-app/data/app.tesseratiling.Tessera.metainfo.xml \
  crates/tessera-ui/assets/icons/app.tesseratiling.Tessera.svg \
  package-manager-manifests/flathub/
for manifest in .github/workflows/packages/winget/*.yaml; do
  fill "${manifest}" "package-manager-manifests/winget/$(basename "${manifest}")"
done
if grep -rn '@[A-Z0-9_]*@' package-manager-manifests; then
  echo "unfilled marker left in a manifest" >&2
  exit 1
fi
