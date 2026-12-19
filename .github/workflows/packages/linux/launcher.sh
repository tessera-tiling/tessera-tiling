#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Entry point of the tarball (`tessera`) and of the AppImage (`AppRun`): runs the bundled
# binary and points the UI plugin loader at the bundled plugins. The loader's built-in
# default is /usr/lib/tessera, which a relocatable tree does not have.
here=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
export TESSERA_UI_PLUGIN_DIR="$here/usr/lib/tessera"
exec "$here/usr/bin/tessera" "$@"
