#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Notarize the .dmg in two steps, so that nothing has to wait for Apple between them.
# Usage: notarize.sh send <.dmg> <file for the submission id>
#        notarize.sh wait <.dmg> <file with the submission id>
# `wait` asks Apple until the result is final and staples the ticket. A network error only means one more question.
# Exit 75: no result before NOTARY_UNTIL (seconds since 1970; default: one question). Exit 1: Apple refused the file.
# Environment: MACOS_NOTARY_APPLE_ID, MACOS_NOTARY_PASSWORD, MACOS_NOTARY_TEAM_ID; NOTARY_PAUSE=<seconds between questions>
set -euo pipefail
usage='usage: notarize.sh send|wait <item> <file of the submission id>'
step=${1:?$usage}
item=${2:?$usage}
record=${3:?$usage}
pause=${NOTARY_PAUSE:-60}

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

if [ "$step" = send ]; then
    id=$(notary submit "$item" --output-format json | field id)
    [ -n "$id" ] || { echo "Apple gave no submission id for $item" >&2; exit 1; }
    echo "$id" > "$record"
    echo "sent $item, submission id: $id"
    exit 0
fi
[ "$step" = wait ] || { echo "$usage" >&2; exit 2; }

id=$(cat "$record")
echo "submission id: $id"
errors=$(mktemp)
trap 'rm -f "$errors"' EXIT
last=
while :; do
    status=$(notary info "$id" --output-format json 2>"$errors" | field status 2>/dev/null) || status="no answer"
    if [ "$status" != "$last" ]; then
        echo "$(date -u +%FT%TZ) $status"
        [ "$status" != "no answer" ] || without_secrets "$(cat "$errors")"
    fi
    last=$status
    case $status in
    Accepted) break ;;
    "In Progress" | "no answer") ;;
    *)
        notary log "$id" >&2 || echo "the log of Apple cannot be read" >&2
        echo "Apple did not accept submission $id: $status" >&2
        exit 1
        ;;
    esac
    [ "$(date +%s)" -lt "${NOTARY_UNTIL:-0}" ] || { echo "no result from Apple yet, submission $id" >&2; exit 75; }
    sleep "$pause"
done

# The ticket can reach Apple's ticket server a little after the result.
for _ in 1 2 3 4 5; do
    xcrun stapler staple "$item" && exit 0
    sleep "$pause"
done
echo "Apple accepted submission $id, but the ticket cannot be stapled" >&2
exit 1
