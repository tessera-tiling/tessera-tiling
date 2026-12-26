#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import socket
import stat
import sys

path = sys.stdin.readline(4096).rstrip('\n')
info = os.lstat(path)
if os.path.basename(path) != 'tessera-gnome.sock' or not stat.S_ISSOCK(info.st_mode) or info.st_uid != 1001:
    raise SystemExit('invalid test socket')
sock = socket.socket(socket.AF_UNIX)
sock.connect(path)
sock.settimeout(3)
try:
    data = sock.recv(1)
    result = 'eof' if not data else 'open'
except ConnectionResetError:
    result = 'reset'
except socket.timeout:
    result = 'timeout'
print(os.getuid(), result)
