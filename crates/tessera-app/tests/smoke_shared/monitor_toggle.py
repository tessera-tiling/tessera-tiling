# SPDX-License-Identifier: GPL-3.0-or-later
"""Remove one output on a disposable two-monitor desktop. EOF always restores it."""
import json
import re
import subprocess
import sys

desktop, side = sys.argv[1:]
index = int(side)

def run(*args):
    return subprocess.check_output(args, text=True)

def mutter():
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    interface = 'org.gnome.Mutter.DisplayConfig'
    def call(name, args=None):
        return bus.call_sync(interface, '/org/gnome/Mutter/DisplayConfig', interface,
                             name, args, None, Gio.DBusCallFlags.NONE, 10000, None).unpack()
    def state():
        return call('GetCurrentState')
    _, monitors, logical, _ = state()
    modes = {spec[0]: next(m[0] for m in choices if m[-1].get('is-current'))
             for spec, choices, _ in monitors}
    original = [(x, y, scale, transform, primary, [(s[0], modes[s[0]], {}) for s in specs])
                for x, y, scale, transform, primary, specs, _ in sorted(logical)]
    assert len(original) == 2
    def apply(rows):
        call('ApplyMonitorsConfig', GLib.Variant('(uua(iiduba(ssa{sv}))a{sv})',
                                                (state()[0], 1, rows, {})))
    keep = original[1-index]
    return lambda: apply([(0, 0, keep[2], keep[3], True, keep[5])]), lambda: apply(original)

def commands():
    if desktop == 'GNOME':
        return mutter()
    if desktop == 'KDE':
        enabled = sorted((o for o in json.loads(run('kscreen-doctor', '-j'))['outputs']
                          if o['enabled']), key=lambda o:o['pos']['x'])
        assert len(enabled) == 2
        target = 'output.' + str(enabled[index]['id'])
        return (lambda: run('kscreen-doctor', target+'.disable'),
                lambda: run('kscreen-doctor', target+'.enable',
                            target+'.position.'+str(enabled[index]['pos']['x'])+',0'))
    outputs = sorted(re.findall(r'^(\S+) connected (?:primary )?(\d+x\d+)\+(\d+)\+(\d+)',
                                run('xrandr', '--query'), re.M), key=lambda o:int(o[2]))
    assert len(outputs) == 2
    name, mode, x, y = outputs[index]
    return (lambda: run('xrandr','--output',name,'--off'),
            lambda: run('xrandr','--output',name,'--mode',mode,'--pos',x+'x'+y))

try:
    remove, restore = commands()
except Exception as error:
    print('UNRUN', error, flush=True)
    sys.exit(3)
print('ready', flush=True)
if sys.stdin.readline():
    try:
        remove()
        print('removed', flush=True)
        sys.stdin.readline()
    finally:
        restore()
