Name:           bellbird
Version:        %{bellbird_version}
Release:        1%{?dist}
Summary:        Offline document to LaTeX converter
License:        GPL-3.0-or-later
URL:            https://github.com/diegopn/bellbird

%description
Bellbird converts supported documents to structured LaTeX on the local computer.

%prep

%build

%install
cd "%{bellbird_source}"
bash scripts/install-linux.sh "%{buildroot}" "%{bellbird_source}/target/package-locale"

%files
%license /usr/share/licenses/bellbird/LICENSE
/usr/bin/bellbird
/usr/share/applications/io.github.diegopn.Bellbird.desktop
/usr/share/metainfo/io.github.diegopn.Bellbird.metainfo.xml
/usr/share/icons/hicolor/*/*/*
/usr/share/locale/*/LC_MESSAGES/io.github.diegopn.Bellbird.mo
