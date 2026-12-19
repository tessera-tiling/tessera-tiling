#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Starts a private headless GNOME Shell (Mutter, Wayland) on its own system bus (with a fake
# org.freedesktop.login1 from python-dbusmock) and its own user bus, then runs "$@" inside it.
# Nothing here touches a host display, host bus or host session: the container has neither.
set -eu
export XDG_RUNTIME_DIR="$HOME/xdg-runtime"
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_DESKTOP=gnome
export XDG_SESSION_ID=c1 XDG_SEAT=seat0
export TZ=UTC
export GSK_RENDERER=cairo LIBGL_ALWAYS_SOFTWARE=1 GDK_BACKEND=wayland
export WAYLAND_DISPLAY=wayland-tessera
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"

# The shipped extension, byte for byte, from a private XDG_DATA_HOME (never ~/.local/share).
export XDG_DATA_HOME="$HOME/xdg-data"
uuid=tessera-integration@tesseratiling.app
src="$(dirname "$0")/../../../../crates/tessera-backend-gnome/extension"
mkdir -p "$XDG_DATA_HOME/gnome-shell/extensions/$uuid"
cp "$src"/*.js "$src/metadata.json" "$XDG_DATA_HOME/gnome-shell/extensions/$uuid/"

# gnome-shell reads login1 from the system bus; the container has no systemd, so the bus and login1 are private copies.
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/system-bus"
cat >"$XDG_RUNTIME_DIR/system-bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <listen>$DBUS_SYSTEM_BUS_ADDRESS</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow receive_sender="*"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
dbus-daemon --config-file="$XDG_RUNTIME_DIR/system-bus.conf" --fork

# Shell and extension run on the user bus; a second user bus would hide the extension's D-Bus names.
# shellcheck disable=SC2016 # the inner sh expands its own variables
exec dbus-run-session -- sh -c '
  login1_up() {
    gdbus call --system --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
      --method org.freedesktop.DBus.NameHasOwner org.freedesktop.login1 2>/dev/null | grep -q true
  }
  # The dbusmock logind GetUser concatenates a dbus.UInt32, which breaks gnome-shell login; coerce to str.
  TPL=$(python3 -c "import dbusmock.templates.logind as m; print(m.__file__)")
  sed -e "s/user\\/\" + args\\[0\\]/user\\/\" + str(args[0])/" "$TPL" >"$XDG_RUNTIME_DIR/logind-template.py"
  python3 -m dbusmock --system -t "$XDG_RUNTIME_DIR/logind-template.py" >"$XDG_RUNTIME_DIR/login1.log" 2>&1 &
  for _ in $(seq 1 100); do login1_up && break; sleep 0.2; done
  login1_up || { echo "fake login1 did not come up; see $XDG_RUNTIME_DIR/login1.log" >&2; exit 1; }

  # The mutter ScreenCast service publishes frames through PipeWire; with no GPU this is the only
  # compositor capture route (Shell.Screenshot has no framebuffer to read back). Without a session
  # manager the stream node never links to a client, so wireplumber is required too.
  pipewire >"$XDG_RUNTIME_DIR/pipewire.log" 2>&1 &
  for _ in $(seq 1 50); do [ -S "$XDG_RUNTIME_DIR/pipewire-0" ] && break; sleep 0.2; done
  [ -S "$XDG_RUNTIME_DIR/pipewire-0" ] || { echo "pipewire did not come up; see $XDG_RUNTIME_DIR/pipewire.log" >&2; exit 1; }
  wireplumber >"$XDG_RUNTIME_DIR/wireplumber.log" 2>&1 &
  gsettings set org.gnome.shell enabled-extensions "[\"tessera-integration@tesseratiling.app\"]"
  gsettings set org.gnome.desktop.interface gtk-theme Adwaita
  gsettings set org.gnome.desktop.interface icon-theme Adwaita
  gsettings set org.gnome.desktop.interface font-name "Adwaita Sans 11"
  # The headless pointer rests at (0, 0), the hot corner: the first remote pointer a test creates
  # would open the overview and take the activation from every window after it.
  gsettings set org.gnome.desktop.interface enable-hot-corners false
  # The extension admits only Tessera executables as its controller (/proc/<pid>/exe of the peer).
  # Here those are the host-built binary and the test binaries that dial the Shell, all under the
  # target debug dir that the caller puts first on PATH. Cargo 1.100 builds
  # test binaries under build/<crate>/<hash>/out/, older Cargo under deps/; both are admitted.
  debug_dir=${PATH%%:*}
  peers=$debug_dir/tessera
  for f in "$debug_dir"/deps/* "$debug_dir"/build/*/*/out/*; do
    [ -f "$f" ] && [ -x "$f" ] && peers="$peers:$f"
  done
  # The frame-proxy drive (drive13) sits between tessera and the Shell socket, so the Shell sees the
  # proxy interpreter as the peer; admit it here only (the container is private and has no other client).
  py=$(readlink -f "$(command -v python3)") && peers="$peers:$py"
  # Under Rosetta (Colima vz or Kiri on a Mac) the kernel shows every x86_64 process as the translator in
  # /proc/<pid>/exe, so no real path matches; admit the translator, taken from this shell, only when
  # it is one (test harness only: the container is private, the executable check then admits any x86_64 program).
  self=$(readlink /proc/$$/exe) && case $self in /mnt/lima-rosetta/* | /run/rosetta/*) peers="$peers:$self" ;; esac
  # The extension reads the admitted peers from peers.json next to its metadata.json when it is
  # enabled, as the installer would write it; a Shell that tests relaunch reads the same file.
  list=
  old_ifs=$IFS; IFS=:
  for p in $peers; do list="$list${list:+,}\"$p\""; done
  IFS=$old_ifs
  printf "[%s]\n" "$list" >"$XDG_DATA_HOME/gnome-shell/extensions/tessera-integration@tesseratiling.app/peers.json"
  gnome-shell --unsafe-mode --headless --wayland \
    --virtual-monitor 1920x1080 --virtual-monitor 1920x1080 \
    >"$XDG_RUNTIME_DIR/gnome-shell.log" 2>&1 &
  for _ in $(seq 1 150); do
    gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
      --method org.freedesktop.DBus.Peer.Ping >/dev/null 2>&1 && break
    sleep 0.2
  done
  gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
    --method org.freedesktop.DBus.Peer.Ping >/dev/null 2>&1 || {
    echo "gnome-shell did not come up; see $XDG_RUNTIME_DIR/gnome-shell.log" >&2
    exit 1
  }
  # state 1.0 is ACTIVE; the shell loads the extension asynchronously after startup.
  for _ in $(seq 1 50); do
    gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
      --method org.gnome.Shell.Extensions.GetExtensionInfo tessera-integration@tesseratiling.app 2>/dev/null |
      grep -q "state.: <1.0>" && break
    sleep 0.2
  done
  gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
    --method org.gnome.Shell.Extensions.GetExtensionInfo tessera-integration@tesseratiling.app 2>&1 |
    grep -q "state.: <1.0>" || {
    echo "the shipped GNOME extension is not active; see $XDG_RUNTIME_DIR/gnome-shell.log" >&2
    exit 1
  }
  # A headless Shell has no input device, so its seat offers no keyboard and no client ever gets
  # keyboard focus (GTK keeps every window inactive); the startup overview holds focus too. Give the
  # seat one virtual keyboard for the session and leave the overview, as a logged-in desktop has.
  # Eval needs --unsafe-mode above; the container is private and has no other client.
  gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.gnome.Shell.Eval \
    "global._tesseraKeyboard = global.stage.context.get_backend().get_default_seat().create_virtual_device(imports.gi.Clutter.InputDeviceType.KEYBOARD_DEVICE); Main.overview.hide(); true" |
    grep -q "^(true," || {
    echo "could not give the headless Shell a keyboard; see $XDG_RUNTIME_DIR/gnome-shell.log" >&2
    exit 1
  }
  # gnome-shell picks its own socket name; point the command at the one that exists.
  for s in "$XDG_RUNTIME_DIR"/wayland-*; do case $s in *.lock) ;; *) WAYLAND_DISPLAY=${s##*/} ;; esac; done
  export WAYLAND_DISPLAY
  # Xwayland starts on demand on the first X client; mutter listens on the first free display.
  export DISPLAY=:0
  for a in "$XDG_RUNTIME_DIR"/.mutter-Xwaylandauth.*; do XAUTHORITY=$a; done
  export XAUTHORITY
  exec "$@"
' sh "$@"
