# The release binary is built before rpmbuild and has no debug source files.
%global debug_package %{nil}

Name:           bellbird
Version:        %{bellbird_version}
Release:        1%{?dist}
Summary:        Document to LaTeX converter for GNOME
License:        GPL-3.0-or-later
URL:            https://github.com/diegopn/bellbird

%description
Bellbird is an offline GNOME app for converting documents into structured LaTeX. Open a document, choose an academic template, and copy or export the result as a single .tex file.

Features

- Import DOC, DOCX, ODT, EPUB, HTML, Markdown, Org, reStructuredText, plain text and existing LaTeX files.
- Choose ABNT (abnTeX2), IEEE (IEEEtran), ACM (acmart), Elsevier (elsarticle) or Springer Nature (sn-jnl).
- Preview the LaTeX source with line numbers and copy it to the clipboard or export it to a file.
- Keep author information and image descriptions from the source when available.

Bellbird processes files on your computer without an account or internet access. It does not compile PDFs or export separate image or bibliography files.

The interface is available in English, Brazilian Portuguese, Spanish, French and Italian.

%prep

%build

%install
cd "%{bellbird_source}"
bash scripts/install-linux.sh "%{buildroot}" "%{bellbird_source}/target/package-locale"
%if 0%{?bellbird_repository}
install -Dm644 "%{bellbird_repository_key}" "%{buildroot}/etc/pki/rpm-gpg/RPM-GPG-KEY-bellbird"
install -Dm644 packaging/linux/bellbird.repo "%{buildroot}/etc/yum.repos.d/bellbird.repo"
%endif

%files
%license /usr/share/licenses/bellbird/LICENSE
/usr/bin/bellbird
/usr/share/applications/io.github.diegopn.Bellbird.desktop
/usr/share/metainfo/io.github.diegopn.Bellbird.metainfo.xml
/usr/share/icons/hicolor/*/*/*
/usr/share/locale/*/LC_MESSAGES/io.github.diegopn.Bellbird.mo
%if 0%{?bellbird_repository}
%config(noreplace) /etc/yum.repos.d/bellbird.repo
/etc/pki/rpm-gpg/RPM-GPG-KEY-bellbird
%endif
