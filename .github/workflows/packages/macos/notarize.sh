#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Notarize one item and staple Apple's ticket to it.
# Usage: notarize.sh <item: .app or .dmg> <file to send: a zip of the app, or the .dmg>
# Sends the file once, then asks Apple for the result until it is final. A network error only means
# one more question. Fails when Apple refuses the file, or has no result after NOTARY_MINUTES (default 120).
# Environment: MACOS_NOTARY_APPLE_ID, MACOS_NOTARY_PASSWORD, MACOS_NOTARY_TEAM_ID; NOTARY_PAUSE=<seconds between questions>
set -euo pipefail
item=${1:?usage: notarize.sh <item> <file to send>}
file=${2:?usage: notarize.sh <item> <file to send>}
minutes=${NOTARY_MINUTES:-120}
pause=${NOTARY_PAUSE:-30}

notary() {
    xcrun notarytool "$@" --apple-id "$MACOS_NOTARY_APPLE_ID" \
        --password "$MACOS_NOTARY_PASSWORD" --team-id "$MACOS_NOTARY_TEAM_ID"
}
# The first lines of an error, without the three values of the account.
without_secrets() {
    local text=$1 value
    for value in "$MACOS_NOTARY_APPLE_ID" "$MACOS_NOTARY_PASSWORD" "$MACOS_NOTARY_TEAM_ID"; do
        text=${text//"$value"/***}
    done
    printf '%s\n' "${text:0:600}"
}
field() { python3 -c 'import json, sys; print(json.load(sys.stdin).get(sys.argv[1], ""))' "$1"; }

# Apple finds a ticket by the code hash, so an earlier run that was accepted later counts for the same item.
if xcrun stapler staple "$item" >/dev/null 2>&1; then
    echo "Apple accepted $item before; the ticket is stapled and nothing is sent"
    exit 0
fi

id=$(notary submit "$file" --output-format json | field id)
[ -n "$id" ] || { echo "Apple gave no submission id for $file" >&2; exit 1; }
echo "submission id: $id"

errors=$(mktemp)
trap 'rm -f "$errors"' EXIT
end=$((SECONDS + minutes * 60))
while :; do
    status=$(notary info "$id" --output-format json 2>"$errors" | field status 2>/dev/null) || status="no answer"
    echo "$(date -u +%T) $status"
    [ "$status" != "no answer" ] || without_secrets "$(cat "$errors")"
    case $status in
    Accepted) break ;;
    "In Progress" | "no answer") ;;
    *)
        notary log "$id" >&2 || echo "the log of Apple cannot be read" >&2
        echo "Apple did not accept $file: $status" >&2
        exit 1
        ;;
    esac
    [ "$SECONDS" -lt "$end" ] || { echo "no result from Apple after $minutes minutes, submission $id" >&2; exit 1; }
    sleep "$pause"
done

# The ticket can reach Apple's ticket server a little after the result.
for _ in 1 2 3 4 5; do
    xcrun stapler staple "$item" && exit 0
    sleep "$pause"
done
echo "Apple accepted $file, but the ticket cannot be stapled" >&2
exit 1
