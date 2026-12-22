# Source-tarball recipe for Fedora/RPM: compiles the workspace from a tarball of a checkout.
# Used by the CI `rpmbuild` job and by `semantic-release`. tessera-prebuilt.spec is the
# sibling that repackages an already built payload; this one exists because a distro build
# must compile from source instead. Build it with:
#   TESSERA_PACKAGE_FORMAT=rpm .github/workflows/packages/linux/package.sh
# The build is offline and locked: provision a rust >= 1.100 toolchain and the
# Cargo cache beforehand (e.g. rustup) when the distro does not carry it.
# Reproducible builds: SOURCE_DATE_EPOCH (exported by the release workflow) stamps the
# RPM build time and clamps every packaged file mtime to it.
%global use_source_date_epoch_as_buildtime 1
%global build_mtime_policy clamp_to_source_date_epoch
# The build host name is stamped in the header (the container id on CI): fix it.
# The layout worker ships only in the official build (crates/tessera-pro/packaging.env staged).
# An empty -f list fails the build, so the worker file list lives behind the
# `worker` bcond, which package.sh sets from the staged tree. The flag selects
# the branch: rpm 6 (Fedora 43) leaves the bcond default out of the `with`
# macro, so the core branch only holds when package.sh passes --without worker.
%bcond_without worker
# Cargo strips release binaries, leaving no files for the automatic debug package.
%global debug_package %{nil}

Name:           tessera
Version:        0.1.0~alpha.4
Release:        1%{?dist}
Summary:        Tiling application for Linux desktops
License:        GPL-3.0-or-later
Source0:        %{name}-%{version}.tar.gz
BuildRequires:  cargo >= 1.100
BuildRequires:  rust >= 1.100
BuildRequires:  gcc
BuildRequires:  cmake
BuildRequires:  qt6-qtbase-devel
BuildRequires:  qt6-qtdeclarative-devel
BuildRequires:  qt6-qtsvg-devel
BuildRequires:  kf6-ki18n-devel >= 6.8
BuildRequires:  pkgconfig(gtk4) >= 4.18
BuildRequires:  pkgconfig(xkbcommon)
BuildRequires:  pkgconfig(dbus-1)
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib
BuildRequires:  systemd-rpm-macros
# No window manager or session package is recommended: Tessera drives the session's own
# one, and a recommended Xfce package can pull a display manager onto a GNOME or KDE host.
Suggests:       systemd
# The base package carries no UI toolkit: the binary links neither GTK nor Qt and
# the providers arrive as the plugin libraries the provider packages ship. Each provider
# is an independent package the app finds at run time; the base only recommends one, so
# an installed one satisfies this (KDE keeps Qt alone) and none is ever required.
Recommends:     (tessera-ui-gtk = %{version}-%{release} or tessera-ui-qt = %{version}-%{release})
# Native RPM ELF generators supply shared-library runtime requirements.
AutoReqProv:    yes

# Keep paths defined on RPM toolchains without the Fedora macro packages.
%{!?_metainfodir:%global _metainfodir %{_datadir}/metainfo}
%{!?_userunitdir:%global _userunitdir %{_prefix}/lib/systemd/user}

%description
Tessera arranges application windows into automatic tiling layouts. The
session's window manager or compositor stays in charge: Tessera only asks it to
move and resize windows.

An optional systemd user service is installed but never enabled or started by
this package.


%package -n tessera-ui-gtk
Summary:        GTK 4 UI provider for Tessera
Requires:       %{name} = %{version}-%{release}
Requires:       gtk4 >= 4.18
# GTK 4 dlopens libGLESv2.so.2 at run time; gtk4 does not pull it in on Fedora.
Requires:       libglvnd-gles
# Loaded at run time when present; without it the provider falls back to plain GTK.
Recommends:     libadwaita >= 1.5
Provides:       tessera-ui = %{version}-%{release}
AutoReqProv:    yes

%description -n tessera-ui-gtk
Provides the GTK 4 UI provider plugin for Tessera (libtessera_ui_plugin_gtk.so).

%package -n tessera-ui-qt
Summary:        Qt 6 and Kirigami UI provider for Tessera
Requires:       %{name} = %{version}-%{release}
Requires:       qt6-qtbase
Requires:       qt6-qtdeclarative
Requires:       kf6-kirigami
Requires:       kf6-kirigami-addons
# kf6-kdeclarative ships org.kde.kquickcontrols, which ShortcutDelegate.qml imports; without it
# the whole Preferences window fails to load.
Requires:       kf6-kdeclarative
# The HUD loads the layer-shell overlay only on Wayland and falls back to a plain window.
Recommends:     layer-shell-qt
Provides:       tessera-ui = %{version}-%{release}
AutoReqProv:    yes

%description -n tessera-ui-qt
Provides the Qt 6 and Kirigami UI provider plugin for Tessera (libtessera_ui_plugin_qt.so).

%prep
%autosetup -n %{name}-%{version}

%build
export CARGO_TARGET_DIR=%{_builddir}/%{name}-%{version}/target
# C and C++ built by the crates' build scripts embed assert() __FILE__ paths in .rodata; rustc's
# remap does not reach cc. Append to the distro flags.
export CFLAGS="%{build_cflags} -ffile-prefix-map=$CARGO_TARGET_DIR=/build/tessera/target"
export CXXFLAGS="%{build_cxxflags} -ffile-prefix-map=$CARGO_TARGET_DIR=/build/tessera/target"
# The base binary carries no UI toolkit: the providers arrive as the plugin
# libraries the tessera-ui-gtk and tessera-ui-qt packages ship.
# The worker is built on its own: its `sidecar` default feature is what builds the
# tessera-layout-worker binary, and `--no-default-features` would drop it.
# crates/tessera-pro/packaging.env names the packages of the official build; without it this builds the core
# (tessera-app, no layout worker).
if [ -f crates/tessera-pro/packaging.env ]; then
. ./crates/tessera-pro/packaging.env
cargo build --release --locked --offline -p "$TESSERA_WORKER_PACKAGE"
cargo build --release --locked --offline -p "$TESSERA_OFFICIAL_PACKAGE" \
    --no-default-features \
    --features ui-plugins
else
cargo build --release --locked --offline -p tessera-app --no-default-features --features ui-plugins
fi
cargo build --release --locked --offline -p tessera-ui-plugin-gtk -p tessera-ui-plugin-qt

%check
export CARGO_TARGET_DIR=%{_builddir}/%{name}-%{version}/target
# Headless: the tessera-ui-gtk-toolkit unit tests need a display (several call gtk4::init() and abort or
# SIGSEGV without one), so they run in the XFCE smoke procedure instead.
cargo nextest run --locked --offline --workspace --exclude tessera-ui-gtk --exclude tessera-ui-gtk-toolkit --lib --bins
desktop-file-validate crates/tessera-app/data/app.tesseratiling.Tessera.desktop
metainfo=crates/tessera-app/data/app.tesseratiling.Tessera.metainfo.xml
if command -v appstream-util >/dev/null; then
    appstream-util validate-relax --nonet "$metainfo"
else
    appstreamcli validate --no-net --strict "$metainfo"
fi

%install
%if %{with worker}
. crates/tessera-pro/packaging.env
%endif
install -Dm755 "target/release/${TESSERA_OFFICIAL_BIN:-tessera}" %{buildroot}%{_bindir}/tessera
%if %{with worker}
# Only the official build has the layout worker; %files reads the list written here.
install -Dm755 target/release/tessera-layout-worker %{buildroot}%{_bindir}/tessera-layout-worker
echo %{_bindir}/tessera-layout-worker >worker.files
bash .github/workflows/packages/check-edition.sh official %{buildroot}%{_bindir}/tessera
%else
bash .github/workflows/packages/check-edition.sh core %{buildroot}%{_bindir}/tessera
%endif
install -Dm644 crates/tessera-app/data/app.tesseratiling.Tessera.desktop \
    %{buildroot}%{_datadir}/applications/app.tesseratiling.Tessera.desktop
install -Dm644 crates/tessera-app/data/app.tesseratiling.Tessera.metainfo.xml \
    %{buildroot}%{_metainfodir}/app.tesseratiling.Tessera.metainfo.xml
install -Dm644 crates/tessera-ui/assets/icons/app.tesseratiling.Tessera.svg \
    %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/app.tesseratiling.Tessera.svg
install -Dm644 crates/tessera-ui/assets/icons/tessera-window.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/tessera-window.svg
for icon in crates/tessera-ui/assets/icons/app.tesseratiling.Tessera-*-symbolic.svg crates/tessera-ui/assets/icons/tessera-app-*-symbolic.svg; do
    install -Dm644 "$icon" "%{buildroot}%{_datadir}/icons/hicolor/scalable/apps/${icon##*/}"
done
install -Dm644 crates/tessera-ui/assets/icons/tessera-tray.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/status/tessera-tray.svg
install -Dm644 crates/tessera-ui/assets/icons/tessera-tray-disabled.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/status/tessera-tray-disabled.svg
install -Dm644 crates/tessera-app/data/tessera.service %{buildroot}%{_userunitdir}/tessera.service
install -Dm644 crates/tessera-app/data/tessera.1 %{buildroot}%{_mandir}/man1/tessera.1
install -Dm644 crates/tessera-app/data/completions/tessera.bash \
    %{buildroot}%{_datadir}/bash-completion/completions/tessera
install -Dm644 crates/tessera-app/data/completions/_tessera \
    %{buildroot}%{_datadir}/zsh/site-functions/_tessera
install -Dm644 crates/tessera-app/data/completions/tessera.fish \
    %{buildroot}%{_datadir}/fish/vendor_completions.d/tessera.fish
# The About page opens %{_datadir}/licenses/tessera/THIRD_PARTY_LICENSES.txt: install it at that fixed
# path (%%license alone follows the distribution's _docdir_fmt, e.g. tessera-0.1.0 on some builders).
# crates/tessera-pro/packaging.env names the licence and notices of the official build; the core ships its own.
TESSERA_OFFICIAL_LICENSE=LICENSE
if [ -f crates/tessera-pro/packaging.env ]; then . ./crates/tessera-pro/packaging.env; fi
install -Dm644 "${TESSERA_LICENSE_FILE:-$TESSERA_OFFICIAL_LICENSE}" %{buildroot}%{_datadir}/licenses/tessera/LICENSE
install -Dm644 "THIRD_PARTY_LICENSES.txt" %{buildroot}%{_datadir}/licenses/tessera/THIRD_PARTY_LICENSES.txt
install -Dm755 target/release/libtessera_ui_plugin_gtk.so %{buildroot}/usr/lib/tessera/libtessera_ui_plugin_gtk.so
install -Dm755 target/release/libtessera_ui_plugin_qt.so %{buildroot}/usr/lib/tessera/libtessera_ui_plugin_qt.so
# Deliberately no %%pre/%%post/%%preun/%%postun scriptlets: the user service is
# never enabled, started or removed by the package.

%if %{with worker}
%files -f worker.files
%else
%files
%endif
%license %{_datadir}/licenses/tessera/LICENSE
%license %{_datadir}/licenses/tessera/THIRD_PARTY_LICENSES.txt
%{_bindir}/tessera
%{_datadir}/applications/app.tesseratiling.Tessera.desktop
%{_metainfodir}/app.tesseratiling.Tessera.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/app.tesseratiling.Tessera.svg
%{_datadir}/icons/hicolor/scalable/apps/tessera-window.svg
%{_datadir}/icons/hicolor/scalable/apps/app.tesseratiling.Tessera-*-symbolic.svg
%{_datadir}/icons/hicolor/scalable/apps/tessera-app-*-symbolic.svg
%{_datadir}/icons/hicolor/scalable/status/tessera-tray.svg
%{_datadir}/icons/hicolor/scalable/status/tessera-tray-disabled.svg
%{_userunitdir}/tessera.service
%{_mandir}/man1/tessera.1*
%{_datadir}/bash-completion/completions/tessera
%{_datadir}/zsh/site-functions/_tessera
%{_datadir}/fish/vendor_completions.d/tessera.fish


%files -n tessera-ui-gtk
/usr/lib/tessera/libtessera_ui_plugin_gtk.so

%files -n tessera-ui-qt
/usr/lib/tessera/libtessera_ui_plugin_qt.so
%changelog
* Fri Dec 18 2026 Tessera Maintainers <contact@tesseratiling.app> - 0.1.0~alpha.4-1
- Initial development packaging
