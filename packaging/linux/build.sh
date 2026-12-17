#!/bin/sh
# Builds the Linux downloads inside Debian 11 (glibc 2.31), so they run on
# any x86_64 distro from roughly 2020 onward:
#   dist/noicenoize-x86_64.AppImage       one file to download and run
#   dist/noicenoize-x86_64-linux.tar.gz   the same program, to unpack into
#                                         ~/.local or /usr/local
set -eu
cd "$(dirname "$0")/../.."
mkdir -p dist
python3 packaging/third-party-licenses.py dist/THIRD-PARTY-LICENSES.txt

docker run --rm -v "$PWD":/src -w /src -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" rust:1-bullseye bash -euo pipefail -c '
  find /etc/apt -name "*.list" -o -name "*.sources" | xargs sed -i "/security/d"
  apt-get update -qq
  apt-get install -y -qq libasound2-dev pkg-config file wget >/dev/null
  cargo build --release --locked --package noicenoize --target-dir target-portable

  app=/tmp/noicenoize.AppDir
  rm -rf "$app"
  install -Dm755 target-portable/release/noicenoize "$app/usr/bin/noicenoize"
  install -Dm755 packaging/linux/AppRun "$app/AppRun"
  install -Dm644 packaging/linux/noicenoize.desktop "$app/noicenoize.desktop"
  install -Dm644 packaging/linux/noicenoize.svg "$app/noicenoize.svg"
  install -Dm644 packaging/linux/noicenoize.svg "$app/usr/share/icons/hicolor/scalable/apps/noicenoize.svg"
  ln -sf noicenoize.svg "$app/.DirIcon"
  install -Dm644 LICENSE "$app/usr/share/doc/noicenoize/LICENSE"
  install -Dm644 dist/THIRD-PARTY-LICENSES.txt "$app/usr/share/doc/noicenoize/THIRD-PARTY-LICENSES.txt"

  # The tarball has the layout of an install prefix: bin/ and share/.
  tree=/tmp/noicenoize-x86_64-linux
  rm -rf "$tree"
  install -Dm755 target-portable/release/noicenoize "$tree/bin/noicenoize"
  install -Dm644 packaging/linux/noicenoize.desktop "$tree/share/applications/noicenoize.desktop"
  install -Dm644 packaging/linux/noicenoize.svg "$tree/share/icons/hicolor/scalable/apps/noicenoize.svg"
  install -Dm644 LICENSE "$tree/share/doc/noicenoize/LICENSE"
  install -Dm644 dist/THIRD-PARTY-LICENSES.txt "$tree/share/doc/noicenoize/THIRD-PARTY-LICENSES.txt"
  tar -C "$tree" --owner=0 --group=0 --sort=name -czf dist/noicenoize-x86_64-linux.tar.gz bin share

  wget -q -O /tmp/appimagetool https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x /tmp/appimagetool
  ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 /tmp/appimagetool --no-appstream "$app" dist/noicenoize-x86_64.AppImage
  chown -R "$HOST_UID:$HOST_GID" dist target-portable
'
test -x dist/noicenoize-x86_64.AppImage
test -s dist/noicenoize-x86_64-linux.tar.gz
ls -la dist/noicenoize-x86_64.AppImage dist/noicenoize-x86_64-linux.tar.gz
