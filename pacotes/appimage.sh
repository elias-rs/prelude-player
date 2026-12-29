#!/usr/bin/env bash
# Monta o AppImage em entrega/, com a libVLC dentro. Precisa do appimagetool no PATH.
# Uso: bash pacotes/appimage.sh caminho/do/prelude-player
set -euo pipefail
exe=$(realpath "$1")
cd "$(dirname "$0")/.."
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p entrega; saida=$(realpath entrega)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
dir=$tmp/Prelude.AppDir
bash pacotes/appdir.sh "$exe" "$dir"
cat > "$dir/AppRun" <<'RUN'
#!/bin/sh
raiz=$(dirname "$(readlink -f "$0")")
export VLC_PLUGIN_PATH="$raiz/usr/bin/vlc/plugins"
export LD_LIBRARY_PATH="$raiz/usr/bin/vlc:$raiz/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$raiz/usr/bin/prelude-player" "$@"
RUN
chmod +x "$dir/AppRun"
ln -s usr/share/applications/prelude-player.desktop "$dir/prelude-player.desktop"
cp "$dir/usr/share/icons/hicolor/256x256/apps/prelude-player.png" "$dir/prelude-player.png"
ln -s prelude-player.png "$dir/.DirIcon"
ARCH=$(uname -m) appimagetool --no-appstream "$dir" "$saida/PreludePlayer-$versao-Linux.AppImage"
