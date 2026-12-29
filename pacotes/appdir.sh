#!/usr/bin/env bash
# Monta uma pasta com o Prelude, a libVLC e só os plugins de áudio dela.
# Uso: appdir.sh <executável> <pasta de saída>
set -euo pipefail
raiz=$(cd "$(dirname "$0")/.." && pwd)
exe=$1; dir=$2
libdir=/usr/lib/$(uname -m)-linux-gnu
rm -rf "$dir"
install -Dm755 "$exe" "$dir/usr/bin/prelude-player"
mkdir -p "$dir/usr/share" "$dir/usr/lib" "$dir/usr/bin/vlc/plugins"
cp -r "$raiz/linux/share/." "$dir/usr/share/"
install -Dm644 "$raiz/LICENSE" "$dir/usr/share/doc/prelude-player/LICENSE"
[ -f /usr/share/doc/libvlc5/copyright ] && install -Dm644 /usr/share/doc/libvlc5/copyright "$dir/usr/share/doc/prelude-player/VLC-copyright"

cp -L "$libdir/libvlc.so.5" "$libdir/libvlccore.so.9" "$dir/usr/bin/vlc/"
cd "$libdir/vlc/plugins"
for p in access/libfilesystem demux/lib{mp4,ogg,flacsys,wav,aiff,au,asf,mkv,es,ps,tta,xa,caf,mpc,mod,playlist} \
         codec/lib{avcodec,mpg123,vorbis,opus,flac,faad,a52,dca,speex,adpcm,araw,lpcm,mad,g711,aes3} \
         packetizer/libpacketizer_{flac,mpeg4audio,mpegaudio,a52,dts} \
         audio_output/lib{alsa,pulse} audio_mixer/lib{float,integer}_mixer \
         audio_filter/lib{audio_format,equalizer,scaletempo,trivial_channel_mixer,simple_channel_mixer,ugly_resampler,samplerate,speex_resampler,gain,normvol} \
         meta_engine/libtaglib meta_engine/libfolder misc/liblogger; do
  if [ -f "${p}_plugin.so" ]; then install -Dm644 "${p}_plugin.so" "$dir/usr/bin/vlc/plugins/${p}_plugin.so"; fi
done

# Dependências dos plugins e do app. Ficam de fora as que todo Linux de mesa já tem
# e que precisam ser as do sistema (libc, vídeo, som, fontes).
fora='^(ld-linux.*|linux-vdso|libc|libm|libdl|libpthread|librt|libresolv|libstdc\+\+|libgcc_s|libGL.*|libEGL.*|libGLX.*|libGLdispatch|libdrm|libgbm|libX.*|libxcb.*|libwayland.*|libxkbcommon.*|libasound|libpulse.*|libfontconfig|libfreetype|libexpat|libz|libdbus.*|libsystemd|libudev|libvlc|libvlccore)\.so'
find "$dir/usr/bin" -type f \( -name '*.so*' -o -name prelude-player \) -print0 | LD_LIBRARY_PATH="$dir/usr/bin/vlc" xargs -0 -n1 ldd 2>/dev/null \
  | awk '$2=="=>" && $3 ~ /^\// {print $3}' | sort -u | while read -r lib; do
    nome=$(basename "$lib")
    if ! [[ $nome =~ $fora ]]; then cp -L "$lib" "$dir/usr/lib/$nome"; fi
  done
strip --strip-unneeded "$dir"/usr/lib/* 2>/dev/null || true
