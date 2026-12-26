#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# The macOS files join a release that is already public. Steps of the job notarize-macos of release.yml:
#   send    send the .dmg to Apple; writes the submission id to notary/id
#   wait    ask Apple, then staple the .dmg and the app of the .zip; writes waiting=true without a result;
#           with LAST_QUESTION=true that is an error
#   check   verify the files
# Steps of the job publish-macos:
#   sums    write the checksum file of the macOS files
#   upload  add the files to the release, the .dmg last: a release with the .dmg is complete
# Reads built/, the artifact of build-macos: BUILD-INFO.txt and dist/. Without notary/id the files go out as they are.
#
# One submission is enough: the ticket of the .dmg also names the app inside.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
version=${RELEASE_VERSION:?}
stem="tessera-$version-macos-universal"
dmg="built/dist/$stem.dmg"
zip="built/dist/$stem.zip"

case ${1:?usage: publish-files.sh send|wait|check|sums|upload} in
send)
    case $(cat built/BUILD-INFO.txt) in *signing=developer-id*) ;; *) echo "ad-hoc signature: nothing to send"; exit 0 ;; esac
    mkdir -p notary
    bash "$here/notarize.sh" send "$dmg" notary/id
    ;;
wait)
    [ -f notary/id ] || exit 0
    code=0
    NOTARY_UNTIL=$(($(date +%s) + 900)) bash "$here/notarize.sh" wait "$dmg" notary/id || code=$?
    if [ "$code" -eq 75 ] && [ "${LAST_QUESTION:-false}" != true ]; then
        echo "waiting=true" >> "$GITHUB_OUTPUT"
        exit 0
    fi
    [ "$code" -ne 75 ] || echo "::error::Apple gave no result in 6 hours. $version is public without its macOS files. Choose \"Re-run failed jobs\" later to ask again." >&2
    [ "$code" -eq 0 ] || exit 1
    app=$(mktemp -d)
    ditto -x -k "$zip" "$app"
    xcrun stapler staple "$app/Tessera.app"
    ditto -c -k --norsrc --noextattr --noqtn --keepParent "$app/Tessera.app" "$zip"
    sed 's/^notarized=.*/notarized=true/' built/BUILD-INFO.txt > built/record
    mv built/record built/BUILD-INFO.txt
    ;;
check)
    record=$(cat built/BUILD-INFO.txt)
    case $record in *"version=$version"$'\n'*) ;; *) echo "built/ is not of $version" >&2; exit 1 ;; esac
    case $record in *signing=developer-id*) export CODESIGN_IDENTITY=developer-id ;; esac
    case $record in *notarized=true*) export NOTARIZED=true ;; esac
    bash "$here/verify-artifacts.sh" "$version" built/dist
    ;;
sums) (cd built/dist && sha256sum "$stem.zip" "$stem.dmg" "$stem-dSYM.zip") | tee "$RUNNER_TEMP/SHA256SUMS" ;;
upload)
    # The published SHA256SUMS is signed and stays as it is.
    cp "$RUNNER_TEMP/SHA256SUMS" built/dist/SHA256SUMS-macos
    # Named one by one: dist/ also holds the build record from before the notarization.
    others=("$zip" "built/dist/$stem-dSYM.zip" built/dist/SHA256SUMS-macos)
    if [ -f "$RUNNER_TEMP/SHA256SUMS.asc" ]; then
        cp "$RUNNER_TEMP/SHA256SUMS.asc" built/dist/SHA256SUMS-macos.asc
        others+=(built/dist/SHA256SUMS-macos.asc)
    fi
    gh release upload "$version" "${others[@]}" --clobber
    gh release view "$version" --json body --jq .body > "$RUNNER_TEMP/page.md"
    python3 "$here/../release/macos-text.py" "$version" built/BUILD-INFO.txt "$RUNNER_TEMP/page.md"
    gh release edit "$version" --notes-file "$RUNNER_TEMP/page.md"
    gh release upload "$version" "$dmg" --clobber
    ;;
*) exit 2 ;;
esac
