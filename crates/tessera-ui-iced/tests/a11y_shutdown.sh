#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Run in the X11 test session. A worker's PASS alone cannot prove a clean shutdown.
set -eu
for attempt in {1..10}; do
    echo "Accessibility shutdown $attempt/10"
    output=$(cargo test --locked -p tessera-ui-iced --test a11y_live) || {
        result=$?
        printf '%s\n' "$output"
        exit "$result"
    }
    printf '%s\n' "$output"
    grep -Fxq 'PASS a11y_live: daemon returned after client finished' <<<"$output"
done
