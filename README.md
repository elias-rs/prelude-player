<p align="center"><a href="https://elias-rs.github.io/prelude-player/"><img src="docs/imagens/capa.webp" alt="Prelude Player: para as músicas que são suas" width="100%"></a></p>

<h1 align="center">Prelude Player</h1>

<p align="center">
  Um player bonito e leve para as músicas que estão no seu aparelho.<br>
  <b>Windows · Linux · Android</b>
</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Baixar a versão 1.1.2" src="https://img.shields.io/badge/baixar-vers%C3%A3o_1.1.2-2FE9CF?style=for-the-badge&labelColor=12142A"></a>
  <a href="https://elias-rs.github.io/prelude-player/"><img alt="Experimentar no navegador" src="https://img.shields.io/badge/experimentar-no_navegador-B85CFF?style=for-the-badge&labelColor=12142A"></a>
</p>

<p align="center">
  <img alt="Feito em Rust" src="https://img.shields.io/badge/feito_em-Rust-B7410E?style=flat-square">
  <a href="LICENSE"><img alt="Licença MIT" src="https://img.shields.io/badge/licen%C3%A7a-MIT-4C8DFF?style=flat-square"></a>
  <img alt="Vibecodado com IA" src="https://img.shields.io/badge/vibecodado-com_IA-B85CFF?style=flat-square">
  <img alt="Sem anúncios" src="https://img.shields.io/badge/an%C3%BAncios-nenhum-1F9D78?style=flat-square">
</p>

<p align="center">
  <a href="#veja">Veja</a> ·
  <a href="#recursos">Recursos</a> ·
  <a href="#baixar">Baixar</a> ·
  <a href="#como-funciona">Como funciona</a> ·
  <a href="#ajude-a-melhorar">Ajudar</a> ·
  <a href="#in-english">English</a>
</p>

<br>

O Prelude toca a sua coleção, sem conta e sem anúncios. As cores da tela nascem da capa de cada disco, e a barra de tempo é uma gota empurrada por ondas que crescem junto com a música.

> [!TIP]
> **Experimente antes de baixar.** A [prancheta de design](https://elias-rs.github.io/prelude-player/) roda no navegador: troque de aparelho, de visual e de tema, abra álbuns, edite playlists e arraste a gota. As músicas de lá são de exemplo e não têm som.

## Veja

<img src="docs/imagens/celular.webp" alt="Três telas no celular: Tocando no tema escuro, Biblioteca e Tocando no tema claro">

<img src="docs/imagens/tablet.webp" alt="Tablet deitado, com a biblioteca à esquerda e o player sempre à vista à direita">

| | |
|:---:|:---:|
| <img src="docs/imagens/tocando-escuro.webp" alt="Tela Tocando no tema escuro"> | <img src="docs/imagens/tocando-claro.webp" alt="Tela Tocando no tema claro"> |
| **As cores vêm da capa** | **Tema claro ou escuro** |
| <img src="docs/imagens/letra.webp" alt="Letra ao lado da capa"> | <img src="docs/imagens/fila.webp" alt="Fila ao lado da capa"> |
| **Letra no tempo da música** | **Fila sempre à mão** |
| <img src="docs/imagens/biblioteca-claro.webp" alt="Lista de músicas no tema claro"> | <img src="docs/imagens/albuns.webp" alt="Grade de álbuns"> |
| **Biblioteca organizada** | **Álbuns, artistas e pastas** |

<details>
<summary><b>Seis visuais no Windows: veja mais três</b></summary>
<br>

**Fluent**, no espírito do Windows 11

<img src="docs/imagens/visual-fluent.webp" alt="Visual Fluent">

**Clássico**, janela polida e lista em colunas

<img src="docs/imagens/visual-classico.webp" alt="Visual Clássico">

**Expressivo**, blocos grandes e player à direita

<img src="docs/imagens/visual-expressivo.webp" alt="Visual Expressivo">

</details>

<sub>As seis imagens da tabela são do app no Linux. As de celular, tablet e dos visuais do Windows são da prancheta de design. Músicas, artistas e capas são fictícios.</sub>

## Recursos

**Para ouvir**
- Toca MP3, FLAC, M4A, AAC, ALAC, OGG, Opus, WAV, WMA, AIFF, APE e muitos outros formatos, com a libVLC
- Letra sincronizada, de arquivos `.lrc` ou gravada na própria música
- Equalizador de 10 faixas, com ajustes prontos
- Fila, aleatório, repetir, velocidade e temporizador para dormir

**Para organizar**
- Músicas, álbuns, artistas, pastas, favoritas e playlists com capa e ordem à sua escolha
- Busca que ignora acentos e, no celular, lateral de A a Z

**Com a sua cara**
- Quatro visuais em qualquer sistema: **Vidro**, **Original**, **Líquido** e **Expressivo**. No Windows, também **Fluent** e **Clássico**
- Fundo, gota e ondas nas cores de cada capa, no tema claro ou escuro

**Em cada aparelho**

| Windows | Linux | Android |
|---|---|---|
| Atalhos que você pode trocar, também globais | Atalhos que você pode trocar | Celular, tablet e dobrável |
| Teclas e painel de mídia do sistema | Teclas de mídia (MPRIS) | Notificação e tela de bloqueio |
| Modo mini, por cima das janelas | Modo mini | Widget em 4x1, 4x2 e 4x4 |
| Ícone próprio para cada formato | `.deb`, AppImage, Flatpak e `.tar.gz` | Android 8 ou mais novo |
| Música na barra de tarefas, com o [Windhawk](windhawk/COMO-INSTALAR.md) | | |

**Privado por natureza**
- Nada sai do aparelho por padrão. Se você ligar os **Recursos Online**, o Prelude procura letras no [LRCLIB](https://lrclib.net) e capas no [MusicBrainz](https://musicbrainz.org) e no [Cover Art Archive](https://coverartarchive.org), enviando só o nome da música, do artista e do álbum. Seus arquivos nunca são alterados. Leia a [política de privacidade](PRIVACIDADE.md).

## Baixar

Tudo fica na página da [**versão mais nova**](../../releases/latest).

| Sistema | Arquivo | Como instalar |
|---|---|---|
| **Windows** 10 e 11, 64 bits | `PreludePlayer-…-Windows.exe` | Abra e siga os passos. Não pede administrador e já vem com tudo |
| **Android** 8 ou mais novo | `PreludePlayer-…-Android-arm64.apk` | Toque no arquivo e autorize a instalação. Celular antigo: use o `armv7` |
| **Ubuntu 24.04, Debian 13** ou mais novos | `prelude-player_…_amd64.deb` | `sudo apt install ./prelude-player_*_amd64.deb` |
| **Outros Linux** | `PreludePlayer-…-Linux.AppImage` | `chmod +x PreludePlayer-*.AppImage` e abra |
| **Linux com Flatpak** | `PreludePlayer-…-Linux.flatpak` | `flatpak install --user PreludePlayer-*.flatpak` |

> [!NOTE]
> O Windows pode avisar que o programa é desconhecido, porque o instalador não tem assinatura paga. Para conferir se o arquivo chegou intacto, compare com o `SHA256SUMS.txt` da mesma página.

## Como funciona

```mermaid
flowchart LR
  N["Núcleo em Rust<br>biblioteca, fila, playlists,<br>letras, cores e ondas"]
  V["libVLC<br>formatos e áudio"]
  N --> PC["Windows e Linux<br>Slint"]
  N --> F["Ponte UniFFI"] --> A["Android<br>Jetpack Compose"]
  V --> PC
  V --> A
```

Um só núcleo cuida das regras, então uma correção vale para todos os sistemas. Cada interface usa a tecnologia que fica melhor na própria casa.

Para compilar no seu computador, com o [Rust](https://rustup.rs) e o VLC 3 instalados:

```bash
git clone https://github.com/elias-rs/prelude-player
cd prelude-player
cargo run --release -p auralis-desktop
```

O passo a passo de cada sistema está no [guia para desenvolver](docs/DESENVOLVER.md).

## Um projeto vibecodado

O dono do Prelude dirigiu as ideias, o design e as decisões; o código foi escrito com ajuda de inteligência artificial. O projeto é aberto justamente para que mais gente possa revisar, corrigir e melhorar. Se você programa, seu olhar é muito bem-vindo. Se está começando, este é um bom lugar para aprender junto.

## Ajude a melhorar

Relatar um erro, testar no seu aparelho, traduzir, desenhar ou programar: tudo conta. Comece pelo [guia de contribuição](CONTRIBUTING.md) ou [abra uma issue](../../issues/new/choose).

Boas ideias para começar:

- [ ] Tela de boas-vindas no Android
- [ ] Outros idiomas, a começar pelo inglês
- [ ] Transição suave entre as músicas
- [ ] Reprodução sem pausas entre faixas
- [ ] Prelude no Flathub e no F-Droid

## In English

**Prelude Player** is a free, open source player for the music files you own, on Windows, Linux and Android. A shared Rust core drives a Slint interface on desktop and Jetpack Compose on Android, with libVLC for playback. No account and no ads; online lyrics and covers are optional and off by default. [Try the interface in your browser](https://elias-rs.github.io/prelude-player/) or [download it](../../releases/latest).

It is a *vibe-coded* project: directed by a human, written with AI assistance, and opened so the community can review and improve it. The interface is in Portuguese for now, and translations are welcome. Licensed under MIT.

## Licença

[MIT](LICENSE): use, modifique, venda e distribua, até em projetos fechados. Só é preciso manter o aviso de autoria. Abrir ou não o seu código é escolha sua.

As peças de outros projetos mantêm as próprias licenças, e o VLC que vai nos instaladores tem regras próprias para quem redistribui. O resumo está no [guia para desenvolver](docs/DESENVOLVER.md#licenças).

Feito com [Rust](https://www.rust-lang.org), [Slint](https://slint.dev), [Jetpack Compose](https://developer.android.com/compose), [UniFFI](https://github.com/mozilla/uniffi-rs) e [libVLC](https://www.videolan.org/vlc/libvlc.html). O Prelude não tem vínculo com a VideoLAN nem com as outras marcas citadas.
