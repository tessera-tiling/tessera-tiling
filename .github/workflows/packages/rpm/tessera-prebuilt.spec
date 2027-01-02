# Prebuilt-payload recipe for Fedora/RPM: repackages a staged payload and compiles nothing.
# Used by `python3 .github/workflows/packages/package.py rpm --output DIR`, which builds the payload first.
# tessera-source.spec is the sibling that compiles from a source tarball (CI rpmbuild and
# semantic-release); this one exists so a release can ship the binaries already built.
# Reproducible builds: SOURCE_DATE_EPOCH (exported by the release workflow) stamps the
# RPM build time and clamps every packaged file mtime to it.
%global use_source_date_epoch_as_buildtime 1
%global build_mtime_policy clamp_to_source_date_epoch
# The build host name is stamped in the header (the container id on CI): fix it.
%global _buildhost reproducible
# The release payload is stripped and has no sources for an automatic debug package.
%global debug_package %{nil}
Name:           tessera
%{!?tessera_version:%global tessera_version 0.1.0}
%{!?tessera_spdx:%global tessera_spdx GPL-3.0-or-later}
Version:        %{tessera_version}
Release:        1%{?dist}
Summary:        Tiling application for Linux desktops
License:        %{tessera_spdx}
Source0:        tessera-payload.tar.gz
Source1:        tessera-files.list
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

%files -n tessera-ui-gtk -f %{_sourcedir}/tessera-ui-gtk-files.list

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

%files -n tessera-ui-qt -f %{_sourcedir}/tessera-ui-qt-files.list

%prep
%setup -q -c -T
tar -xzf %{SOURCE0}

%build
# Binaries were compiled locally before the payload was staged.

%install
mkdir -p %{buildroot}
cp -a usr %{buildroot}/

%files -f %{SOURCE1}

%changelog
* Thu Oct 29 2026 Tessera Maintainers <contact@tesseratiling.app> - 0.1.0-1
- Initial development packaging
