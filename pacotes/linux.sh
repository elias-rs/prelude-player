#!/bin/bash
# Monta o .deb e o .tar.gz a partir de um executável já compilado para Linux.
# Uso: bash pacotes/linux.sh caminho/do/prelude-player
set -euo pipefail
BIN=$(realpath "$1")
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# A versão mais nova da libc que o executável usa
LIBC=$(grep -ao 'GLIBC_2\.[0-9]*' "$BIN" | sort -Vu | tail -1 | cut -d_ -f2)
mkdir -p entrega; SAIDA=$(realpath entrega)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT

D=$T/deb; mkdir -p "$D/DEBIAN" "$D/usr/bin" "$D/usr/share/doc/prelude-player"
cp "$BIN" "$D/usr/bin/prelude-player"; cp -r linux/share "$D/usr/"
echo "Prelude Player: licença MIT (https://opensource.org/license/mit). Usa a libVLC (VideoLAN, LGPL 2.1+) do sistema e o Slint." > "$D/usr/share/doc/prelude-player/copyright"
cat > "$D/DEBIAN/control" <<C
Package: prelude-player
Version: $V
Section: sound
Priority: optional
Architecture: amd64
Depends: libc6 (>= $LIBC), libfontconfig1, libvlc5, vlc-plugin-base, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libwayland-client0, libwayland-egl1
Recommends: xdg-desktop-portal, curl, fonts-inter | fonts-noto-core
Installed-Size: $(du -sk "$D/usr" | cut -f1)
Maintainer: Prelude Player <prelude@localhost>
Description: Player de músicas do seu computador
 Biblioteca, playlists, letras e equalizador. A internet é opcional: só
 para buscar letras e capas, se você ligar.
C
find "$D" -type d -exec chmod 755 {} +; find "$D" -type f -exec chmod 644 {} +; chmod 755 "$D/usr/bin/prelude-player"
dpkg-deb --root-owner-group --build "$D" "$T/p.deb" > /dev/null
cp "$T/p.deb" "$SAIDA/prelude-player_${V}_amd64.deb"

G=$T/prelude-player-$V; mkdir -p "$G"
cp "$BIN" "$G/prelude-player"; cp -r linux/share "$G/"
cat > "$G/instalar.sh" <<'I'
#!/bin/bash
# Instala o Prelude Player só para o seu usuário. Precisa do VLC instalado pelo sistema.
set -e
cd "$(dirname "$0")"
install -Dm755 prelude-player ~/.local/bin/prelude-player
mkdir -p ~/.local/share; cp -r share/. ~/.local/share/
sed -i "s|^Exec=prelude-player|Exec=$HOME/.local/bin/prelude-player|" ~/.local/share/applications/prelude-player.desktop
ldconfig -p 2>/dev/null | grep -q libvlc.so.5 || echo "Falta o VLC. Instale com o gerenciador do seu sistema (Fedora: vlc; Arch: vlc)."
ldconfig -p 2>/dev/null | grep -q libxkbcommon-x11.so || echo "Falta a libxkbcommon-x11. Instale com o gerenciador do seu sistema (Fedora e Arch: libxkbcommon-x11)."
echo "Pronto: procure por Prelude Player no menu."
I
chmod 755 "$G/prelude-player" "$G/instalar.sh"
tar -C "$T" --owner=0 --group=0 --numeric-owner -czf "$SAIDA/PreludePlayer-$V-Linux.tar.gz" "prelude-player-$V"
ls -la "$SAIDA"
