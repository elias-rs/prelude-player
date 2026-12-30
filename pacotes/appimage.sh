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

# Teclado em X11: nem todo Linux tem a libxkbcommon-x11, e sem ela o app não abre.
# As três vão juntas porque a -x11 só combina com a libxkbcommon da mesma versão.
libdir=/usr/lib/$(uname -m)-linux-gnu
mkdir -p "$dir/usr/lib/xkb"
cp -L "$libdir"/{libxkbcommon.so.0,libxkbcommon-x11.so.0,libxcb-xkb.so.1} "$dir/usr/lib/xkb/"
for p in libxkbcommon0 libxkbcommon-x11-0 libxcb-xkb1; do
  if [ -f "/usr/share/doc/$p/copyright" ]; then install -Dm644 "/usr/share/doc/$p/copyright" "$dir/usr/share/doc/prelude-player/$p-copyright"; fi
done
cat > "$dir/AppRun" <<'RUN'
#!/bin/sh
raiz=$(dirname "$(readlink -f "$0")")
export VLC_PLUGIN_PATH="$raiz/usr/bin/vlc/plugins"
export LD_LIBRARY_PATH="$raiz/usr/bin/vlc:$raiz/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
# Só usa a libxkbcommon que vem junto se o sistema não tiver a dele.
if ! PATH="$PATH:/sbin:/usr/sbin" ldconfig -p 2>/dev/null | grep -q 'libxkbcommon-x11\.so\.0'; then
  export LD_LIBRARY_PATH="$raiz/usr/lib/xkb:$LD_LIBRARY_PATH"
fi
exec "$raiz/usr/bin/prelude-player" "$@"
RUN
chmod +x "$dir/AppRun"
ln -s usr/share/applications/prelude-player.desktop "$dir/prelude-player.desktop"
cp "$dir/usr/share/icons/hicolor/256x256/apps/prelude-player.png" "$dir/prelude-player.png"
ln -s prelude-player.png "$dir/.DirIcon"
ARCH=$(uname -m) appimagetool --no-appstream "$dir" "$saida/PreludePlayer-$versao-Linux.AppImage"
