#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
config=${2:?usage: cross_uid_setup.sh prepare\|remove /path/to/vm-ssh.config}
ssh_cmd=(ssh -F "$config")
case ${1:-} in
prepare)
    "${ssh_cmd[@]}" vm-gnome-live 'umask 077; mkdir -p ~/.ssh ~/.local/bin; test -f ~/.ssh/tessera-cross-uid || ssh-keygen -q -t ed25519 -N "" -f ~/.ssh/tessera-cross-uid; ssh-keyscan -t ed25519 127.0.0.1 2>/dev/null > ~/.ssh/tessera-cross-uid-known-hosts; test -s ~/.ssh/tessera-cross-uid-known-hosts'
    "${ssh_cmd[@]}" vm-gnome 'umask 077; mkdir -p ~/.ssh ~/.local/libexec; chmod 700 ~/.ssh; cat > ~/.local/libexec/tessera-cross-uid-probe; chmod 700 ~/.local/libexec/tessera-cross-uid-probe' <"$(dirname "$0")/cross_uid_probe.py"
    "${ssh_cmd[@]}" vm-gnome-live 'cat ~/.ssh/tessera-cross-uid.pub' | "${ssh_cmd[@]}" vm-gnome 'python3 -c '\''import os,sys,tempfile
p=os.path.expanduser("~/.ssh/authorized_keys")
key=sys.stdin.read().strip().split()
assert len(key)>=2
line="restrict,from=\"127.0.0.1,::1\",command=\"/home/tessera/.local/libexec/tessera-cross-uid-probe\" "+" ".join(key[:2])+" tessera-cross-uid\n"
old=open(p).read() if os.path.exists(p) else ""
assert not any(x.endswith(" tessera-cross-uid") and x != line.rstrip() for x in old.splitlines())
if line not in old.splitlines(keepends=True):
 fd,tmp=tempfile.mkstemp(dir=os.path.dirname(p)); os.fchmod(fd,0o600)
 with os.fdopen(fd,"w") as f: f.write(old+("\n" if old and not old.endswith("\n") else "")+line)
 os.replace(tmp,p)
os.chmod(p,0o600)'\'''
    "${ssh_cmd[@]}" vm-gnome-live 'umask 077; cat > ~/.local/bin/tessera-cross-uid-probe <<'\''EOF'\''
#!/bin/sh
exec ssh -i "$HOME/.ssh/tessera-cross-uid" -o IdentitiesOnly=yes -o BatchMode=yes -o UserKnownHostsFile="$HOME/.ssh/tessera-cross-uid-known-hosts" -o StrictHostKeyChecking=yes tessera@127.0.0.1
EOF
chmod 700 ~/.local/bin/tessera-cross-uid-probe'
    ;;
remove)
    "${ssh_cmd[@]}" vm-gnome 'python3 -c '\''import os,tempfile
p=os.path.expanduser("~/.ssh/authorized_keys")
if os.path.exists(p):
 lines=open(p).readlines(); fd,tmp=tempfile.mkstemp(dir=os.path.dirname(p)); os.fchmod(fd,0o600)
 with os.fdopen(fd,"w") as f: f.writelines(x for x in lines if not x.rstrip().endswith(" tessera-cross-uid"))
 os.replace(tmp,p)'\''; rm -f ~/.local/libexec/tessera-cross-uid-probe'
    "${ssh_cmd[@]}" vm-gnome-live 'rm -f ~/.local/bin/tessera-cross-uid-probe ~/.ssh/tessera-cross-uid ~/.ssh/tessera-cross-uid.pub ~/.ssh/tessera-cross-uid-known-hosts'
    ;;
*)
    echo 'usage: cross_uid_setup.sh prepare|remove /path/to/vm-ssh.config' >&2; exit 2
    ;;
esac
