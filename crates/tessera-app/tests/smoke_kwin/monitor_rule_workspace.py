# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the KDE monitor-rule test with at least two virtual desktops."""

import json
import os
import signal
import subprocess
import sys

SERVICE = 'org.kde.KWin'
PATH = '/VirtualDesktopManager'
INTERFACE = SERVICE + '.VirtualDesktopManager'
BUS = ['busctl', '--user', '--json=short']


def prop(name):
    return json.loads(subprocess.check_output(
        [*BUS, 'get-property', SERVICE, PATH, INTERFACE, name], timeout=5
    ))['data']


def call(name, signature, *args):
    subprocess.run([*BUS, 'call', SERVICE, PATH, INTERFACE, name, signature, *args],
                   check=True, timeout=5)


def interrupt(signum, _frame):
    raise SystemExit(128 + signum)


def main(executable):
    original = prop('desktops')
    current = prop('current')
    print(f'KDE desktops before: {original}; current={current}', flush=True)
    old_ids = {row[1] for row in original}
    added = None
    attempted = False
    child = None
    signals = {signal.SIGINT, signal.SIGTERM, signal.SIGHUP}
    for sig in signals:
        signal.signal(sig, interrupt)
    try:
        if len(original) < 2:
            attempted = True
            call('createDesktop', 'us', str(len(original)), 'Tessera monitor rule fixture')
            added, = {row[1] for row in prop('desktops')} - old_ids
        child = subprocess.Popen(
            [executable, '--exact', 'kde_monitor_rule_live', '--ignored', '--nocapture'],
            env={**os.environ, 'TESSERA_KWIN_RULE_WORKSPACE_READY': '1'},
            start_new_session=True,
        )
        return child.wait()
    finally:
        signal.pthread_sigmask(signal.SIG_BLOCK, signals)
        if child is not None:
            # The child and its X clients share this process group. Even if the test was
            # interrupted before its Rust guards ran, close those windows before teardown.
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            child.wait()
        if attempted and added is None:
            created = [row[1] for row in prop('desktops')
                       if row[1] not in old_ids and row[2] == 'Tessera monitor rule fixture']
            if len(created) == 1:
                added, = created
        if prop('current') != current:
            subprocess.run([*BUS, 'set-property', SERVICE, PATH, INTERFACE, 'current', 's', current],
                           check=True, timeout=5)
        if added is not None:
            call('removeDesktop', 's', added)
        restored = prop('desktops')
        restored_current = prop('current')
        print(f'KDE desktops restored: {restored}; current={restored_current}', flush=True)
        if restored != original or restored_current != current:
            raise RuntimeError('KDE workspace topology was not restored')


if __name__ == '__main__':
    sys.exit(main(sys.argv[1]))
