#!/bin/bash
# Monta o instalador do Windows em entrega/. Rode no Git Bash, com o VLC 3 (64 bits) instalado.
set -euo pipefail
cd "$(dirname "$0")/.."
source pacotes/sem-caminhos.sh
cargo build --release -p auralis-desktop -p auralis-setup
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
VLC="${VLC_DIR:-/c/Program Files/VideoLAN/VLC}"
P=target/pacote-windows
rm -rf "$P"; mkdir -p "$P/vlc/plugins" entrega

cp target/release/prelude-player.exe "$P/"
cp -r pacotes/icones "$P/icones" # um por formato; o instalador lê os nomes
cp "$VLC"/{libvlc.dll,libvlccore.dll,COPYING.txt,AUTHORS.txt} "$P/vlc/"
leva() { # pasta e nomes dos módulos: só o que toca música
  local pasta=$1; shift; mkdir -p "$P/vlc/plugins/$pasta"
  for m in "$@"; do cp "$VLC/plugins/$pasta/lib${m}_plugin.dll" "$P/vlc/plugins/$pasta/"; done
}
leva access filesystem
leva audio_filter audio_format equalizer gain mad remap samplerate scaletempo scaletempo_pitch simple_channel_mixer speex_resampler trivial_channel_mixer ugly_resampler
leva audio_mixer float_mixer integer_mixer
leva audio_output directsound mmdevice wasapi waveout
leva codec adpcm aes3 araw avcodec dmo faad flac g711 lpcm mft mpg123 opus speex uleaddvaudio vorbis
leva demux aiff asf au avi caf es flacsys gme mkv mod mp4 mpc nsv ogg ps rawaud real sid smf ts tta voc wav xa
leva meta_engine folder taglib
leva packetizer packetizer_a52 packetizer_copy packetizer_dts packetizer_flac packetizer_mlp packetizer_mpeg4audio packetizer_mpegaudio
leva stream_filter cache_block cache_read inflate prefetch record skiptags
cat > "$P/vlc/LEIA-ME.txt" <<T
Partes da libVLC (projeto VideoLAN), sem nenhuma alteração, para tocar os arquivos de música.
Licença: LGPL 2.1 ou posterior; alguns módulos são GPL 2 ou posterior. Texto em COPYING.txt.
Código-fonte: https://www.videolan.org/vlc/download-sources.html
T

tar -C "$P" --owner=0 --group=0 --numeric-owner -czf target/pacote.tar.gz .
FIM="entrega/PreludePlayer-$V-Windows.exe"
python - "$FIM" <<'T'
import struct, sys
app = open("target/release/prelude-setup.exe", "rb").read()
pacote = open("target/pacote.tar.gz", "rb").read()
open(sys.argv[1], "wb").write(app + pacote + struct.pack("<Q", len(pacote)) + b"PRELUDE1")
T
ls -la "$FIM"
