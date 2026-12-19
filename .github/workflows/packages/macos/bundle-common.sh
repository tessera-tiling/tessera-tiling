# SPDX-License-Identifier: GPL-3.0-or-later
# shellcheck shell=bash
# shellcheck disable=SC2154 # script_dir is set by the sourcing script
# Steps shared by bundle-app.sh and bundle-test-app.sh. Source it; do not run it.
# The caller sets `script_dir` (this directory) first. Per-target differences
# (where the binaries come from, how they are signed) stay in the callers.

# bundle_license: the licence file the official app ships: TESSERA_LICENSE_FILE, or the
# one pro/packaging.env names.
bundle_license() {
    local root="$script_dir/../../../.."
    # shellcheck source=/dev/null
    (. "$root/pro/packaging.env" && echo "${TESSERA_LICENSE_FILE:-$root/$TESSERA_OFFICIAL_LICENSE}")
}

# bundle_notices: the third-party notices the official app ships: the ones pro/packaging.env
# names, else the core's.
bundle_notices() {
    local root="$script_dir/../../../.."
    # shellcheck source=/dev/null
    (. "$root/pro/packaging.env" && echo "$root/${TESSERA_OFFICIAL_THIRD_PARTY:-THIRD_PARTY_LICENSES.txt}")
}

# The executable name the shipped Info.plist declares.
bundle_executable() {
    plutil -extract CFBundleExecutable raw "$script_dir/Info.plist"
}

# bundle_install_metadata <app> <version>: the icon, Info.plist with the version (its numeric
# x.y.z core: CFBundleVersion and CFBundleShortVersionString take no `-alpha.N` suffix)
# and icon name, the localizations, then a lint. The .icns is committed
# (generate-icns.sh), so the icon does not depend on the build host's rsvg-convert.
bundle_install_metadata() {
    local app=$1 version=$2 info="$1/Contents/Info.plist"
    cp "$script_dir/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
    cp "$script_dir/Info.plist" "$info"
    chmod u+w "$info"
    cp -R "$script_dir"/*.lproj "$app/Contents/Resources/"
    cp "$(bundle_license)" "$app/Contents/Resources/LICENSE"
    cp "$(bundle_notices)" "$app/Contents/Resources/THIRD_PARTY_LICENSES.txt"
    plutil -replace CFBundleShortVersionString -string "${version%%-*}" "$info"
    plutil -replace CFBundleVersion -string "${version%%-*}" "$info"
    plutil -replace CFBundleIconFile -string AppIcon "$info"
    plutil -lint "$info"
}

bundle_warn_adhoc() {
    echo "warning: TESSERA_CODESIGN_IDENTITY is unset: ad-hoc signature, the Accessibility (TCC) grant will NOT survive a rebuild (see the wiki install page)" >&2
}

# bundle_resolve_identity <name-or-sha1>: print the SHA-1 of the one valid
# code-signing identity with that display name, or fail naming the candidates
# before `codesign` sees an ambiguous name. A 40-hex value passes through: it
# is already a SHA-1. bundle-app.sh resolves CODESIGN_IDENTITY and TESSERA_CODESIGN_IDENTITY with it.
bundle_resolve_identity() {
    local name=$1 matches
    if [[ "$name" =~ ^[0-9A-Fa-f]{40}$ ]]; then
        printf '%s\n' "$name"
        return 0
    fi
    matches="$(security find-identity -v -p codesigning | awk -v needle="\"$name\"" 'index($0, needle) { print $2 }')"
    case "$(printf '%s' "$matches" | grep -c .)" in
    1) printf '%s\n' "$matches" ;;
    0)
        echo "no valid code-signing identity named '$name' (security find-identity -v -p codesigning)" >&2
        return 1
        ;;
    *)
        echo "several valid code-signing identities named '$name'; pass one SHA-1 in CODESIGN_IDENTITY or TESSERA_CODESIGN_IDENTITY:" >&2
        printf '%s\n' "$matches" >&2
        return 1
        ;;
    esac
}

# bundle_verify <path>: strict check of every slice.
bundle_verify() {
    codesign --verify --strict --all-architectures "$1"
}
