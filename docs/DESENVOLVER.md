# Guia para desenvolver

O app se chamava Auralis; as pastas do código mantêm o nome antigo. A apresentação do projeto está no [README](../README.md).

| Pasta | O que é |
|---|---|
| `crates/auralis-core` | Biblioteca, busca, fila, playlists, letras e cores da capa. Sem `unsafe`. |
| `crates/auralis-vlc` | Conversa com a libVLC 3. |
| `crates/auralis-desktop` | App de Windows e Linux, em Slint. |
| `crates/auralis-ffi` | Ponte do núcleo para o Kotlin (UniFFI). |
| `crates/auralis-setup` | Instalador do Windows. |
| `android/` | App Android, em Jetpack Compose. |
| `windhawk/` | Mod da barra de tarefas e [como instalar](../windhawk/COMO-INSTALAR.md). |
| `pacotes/` | Scripts que montam os instaladores em `entrega/`. |
| `docs/` | A prancheta de design, publicada pelo GitHub Pages. |

## Windows

O instalador fica em `entrega/`. Ele é só para o usuário atual, não pede administrador e já leva as partes de música da libVLC. Para montar de novo, no Git Bash:

```
bash pacotes/windows.sh
```

Para só compilar e abrir (usa o VLC 3 instalado no PC): `cargo run --release -p auralis-desktop`.

**Ícones dos arquivos de música:** o instalador só oferece o Prelude ao Windows, sem tomar o lugar de outro programa. Para os arquivos ganharem o ícone, escolha o Prelude em *Ajustes › Abrir músicas com o Prelude › Escolher*. Os desenhos ficam em `pacotes/icones` e são gerados pelos scripts de `pacotes/icones-fonte`.

## Recursos Online

Desligados até a pessoa ligar. Letras vêm do [LRCLIB](https://lrclib.net); capas, do [MusicBrainz](https://musicbrainz.org) e do [Cover Art Archive](https://coverartarchive.org). Só saem do aparelho o nome da música, do artista e do álbum. O que existe no aparelho tem prioridade, e os arquivos de música nunca são alterados.

Com um firewall, libere `lrclib.net`, `musicbrainz.org`, `coverartarchive.org` e `archive.org`, inclusive os subdomínios. No Linux é preciso ter o `curl`.

## Linux

Em `entrega/` há um `.deb` (Ubuntu 24.04, Debian 13 ou mais novos) e um `.tar.gz` com `instalar.sh` para os demais. Os dois usam o VLC do sistema.

```
sudo apt install ./prelude-player_1.1.2_amd64.deb
```

Para compilar: `sudo apt install build-essential pkg-config libfontconfig-dev vlc`, depois `cargo build --release -p auralis-desktop` e `bash pacotes/linux.sh target/release/prelude-player`.

## Android (8.0 ou mais novo)

Celulares atuais usam o APK `arm64` de `entrega/`; os antigos, o `armv7`. Para gerar de novo (na pasta `android/`, com o Java 21):

```
.\gradlew.bat assembleRelease
```

Ele sai assinado com a chave de teste do seu computador (`~/.android/debug.keystore`). O Android só atualiza um app por cima quando a chave é a mesma: para distribuir a sua versão, crie uma chave própria e guarde uma cópia. Ela nunca entra no repositório.

Precisa do *Android 16 (API 36)* e do *NDK 28.2.13676358* (SDK Manager do Android Studio) e dos alvos do Rust: `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`. O Gradle compila o Rust sozinho.

Mudou a API em `auralis-ffi`? Gere o Kotlin de novo:

```
cargo build -p auralis-ffi
cargo run -p auralis-ffi --features cli --bin uniffi-bindgen -- generate --library target/debug/auralis_ffi.dll --language kotlin --no-format --out-dir android/app/src/main/kotlin
```

## Atalhos no PC

| Tecla | Ação | Tecla | Ação |
|---|---|---|---|
| Espaço | Tocar ou pausar | L | Letra |
| Ctrl+→ / Ctrl+← | Próxima / anterior | Q | Fila |
| → / ← | Avançar / voltar 5 s | E | Equalizador |
| Shift+→ / Shift+← | Avançar / voltar 30 s | Ctrl+T | Tocando agora |
| Home | Recomeçar a música | Ctrl+F | Buscar |
| Ctrl+↑ / Ctrl+↓ | Volume | Ctrl+N | Nova playlist |
| M | Silenciar | Ctrl+M | Modo mini |
| Ctrl+. / Ctrl+, | Mais rápido / devagar | F11 | Tela cheia |
| S / R / F | Aleatório / repetir / favoritar | Esc | Fechar ou voltar |

Todos podem ser trocados em **Ajustes › Atalhos do teclado** (F1), que também liga os atalhos globais. As teclas de mídia do teclado funcionam sempre.

## Letras

Um arquivo `.lrc` ao lado da música, com o mesmo nome, ou a letra gravada nas tags. No Android 11 ou mais novo, o sistema costuma impedir a leitura do `.lrc`; use as tags.

## Onde ficam os dados

Tudo é local. No Windows: `%APPDATA%\Prelude Player` (ajustes e playlists) e `%LOCALAPPDATA%\Prelude Player` (capas). Na primeira abertura, o app copia o que estava nas pastas `Auralis`, sem apagá-las. A variável `AURALIS_DATA` aponta para outra pasta; `AURALIS_VLC_DIR`, para outra libVLC.

## Ainda não tem

Transição suave entre faixas (crossfade), garantia de reprodução sem pausas (gapless), Chromecast e vídeo.

## Testes

```
cargo test -p auralis-core
cargo test -p auralis-ffi
cargo test -p auralis-vlc
cargo test -p auralis-desktop
```

## Antes de publicar instaladores

O Rust grava no executável os caminhos das pastas do computador, com o nome do usuário. Os scripts daqui já trocam esses caminhos por outros neutros. No Linux, rode `source pacotes/sem-caminhos.sh` antes de compilar. Depois, confira:

```
python pacotes/confere.py
```

## AppImage e Flatpak

Depois de compilar no Linux, com `libvlc5`, `vlc-plugin-base` e o [appimagetool](https://github.com/AppImage/appimagetool) instalados:

```
bash pacotes/appimage.sh target/release/prelude-player
```

O Flatpak é montado pelo GitHub: em *Actions*, abra **Pacotes do Linux** e use *Run workflow*. Com a etiqueta de uma versão preenchida, ele também envia para a página dela os arquivos que ainda faltarem.

## Prancheta de design

É HTML, CSS e JavaScript puros, sem instalação. Para abrir no seu computador, sirva a pasta `docs/`:

```
python -m http.server 8000 --directory docs
```

E visite `http://localhost:8000`.

## Licenças

O código do Prelude é [MIT](../LICENSE). As peças de outros projetos mantêm a licença delas:

| Peça | Licença | Observação |
|---|---|---|
| [Slint](https://slint.dev) | Gratuita com atribuição, GPL 3.0 ou comercial, à sua escolha | O Prelude usa a gratuita com atribuição: o aviso fica em *Ajustes › Sobre* |
| [libVLC](https://www.videolan.org/vlc/libvlc.html) | LGPL 2.1 ou posterior | Alguns módulos são GPL 2 ou posterior; ver abaixo |
| [UniFFI](https://github.com/mozilla/uniffi-rs) | MPL 2.0 | Só pede o código das mudanças feitas nela |
| Plus Jakarta Sans | OFL 1.1 | Só na prancheta |
| Outras bibliotecas em Rust | MIT, Apache 2.0, BSD, ISC, Zlib e semelhantes | `cargo metadata` lista todas |

**Vai distribuir um app fechado feito a partir deste?** O código do Prelude permite. O cuidado é com o VLC que vai junto no instalador do Windows e no AppImage: eles incluem módulos GPL. Nesse caso, use só módulos LGPL (a VideoLAN separa os dois tipos nos pacotes `VideoLAN.LibVLC.Windows` e `VideoLAN.LibVLC.Windows.GPL`). Isto é uma orientação, não um parecer jurídico.
