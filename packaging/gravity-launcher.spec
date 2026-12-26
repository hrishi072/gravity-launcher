%global app_id io.github.hrishi072.GravityLauncher

Name:           gravity-launcher
Version:        0.1.1
Release:        1
Summary:        Install and update Google Antigravity apps
License:        GPL-3.0-or-later
URL:            https://github.com/hrishi072/gravity-launcher
Source0:        %{name}-%{version}.tar.gz
Source1:        vendor.tar.gz
BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  pkgconfig(gtk4) >= 4.14
BuildRequires:  pkgconfig(libadwaita-1) >= 1.5
BuildRequires:  systemd-rpm-macros
Requires:       /usr/bin/pkexec
Requires:       hicolor-icon-theme
# Needed by the apps this program installs, not by the program itself. Required
# and not recommended, because without them those apps do not start at all.
Requires:       desktop-file-utils
Requires:       libasound2
Requires:       libgbm1
Requires:       libgtk-3-0
Requires:       mozilla-nss
Requires:       xdg-utils
ExclusiveArch:  x86_64 aarch64

%description
Gravity Launcher installs Antigravity, Antigravity IDE and Antigravity CLI from
Google's own servers, checks every download against the checksum Google
publishes, and keeps the earlier version so you can switch back.

This is an independent project, not affiliated with or endorsed by Google. The
package contains no Google software.

%prep
%autosetup -a1

%build
export CARGO_HOME="$PWD/.cargo-home"
cargo build --release --locked --offline --workspace

%install
install -Dm755 target/release/gravity-launcher %{buildroot}%{_bindir}/gravity-launcher
install -Dm755 target/release/gravity-launcher-gui %{buildroot}%{_bindir}/gravity-launcher-gui
install -Dm755 target/release/gravity-launcher-helper %{buildroot}/usr/libexec/gravity-launcher/helper
install -Dm644 packaging/%{app_id}.policy -t %{buildroot}%{_datadir}/polkit-1/actions
install -Dm644 packaging/%{app_id}.desktop -t %{buildroot}%{_datadir}/applications
install -Dm644 packaging/%{app_id}.metainfo.xml -t %{buildroot}%{_datadir}/metainfo
install -Dm644 packaging/%{app_id}.svg -t %{buildroot}%{_datadir}/icons/hicolor/scalable/apps
install -Dm644 packaging/gravity-launcher-update.service -t %{buildroot}%{_unitdir}
install -Dm644 packaging/gravity-launcher-update.timer -t %{buildroot}%{_unitdir}

%check
export CARGO_HOME="$PWD/.cargo-home"
cargo test --release --locked --offline -p gravity-core

%pre
%service_add_pre gravity-launcher-update.service gravity-launcher-update.timer

%post
%service_add_post gravity-launcher-update.service gravity-launcher-update.timer

%preun
%service_del_preun gravity-launcher-update.service gravity-launcher-update.timer

%postun
%service_del_postun_without_restart gravity-launcher-update.service gravity-launcher-update.timer

%files
%license LICENSE
%doc README.md CHANGELOG.md
%{_bindir}/gravity-launcher
%{_bindir}/gravity-launcher-gui
%dir /usr/libexec/gravity-launcher
/usr/libexec/gravity-launcher/helper
%dir %{_datadir}/polkit-1
%dir %{_datadir}/polkit-1/actions
%{_datadir}/polkit-1/actions/%{app_id}.policy
%{_datadir}/applications/%{app_id}.desktop
%dir %{_datadir}/metainfo
%{_datadir}/metainfo/%{app_id}.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
%{_unitdir}/gravity-launcher-update.service
%{_unitdir}/gravity-launcher-update.timer

%changelog
