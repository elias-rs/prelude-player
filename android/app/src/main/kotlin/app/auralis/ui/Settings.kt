package app.auralis.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.auralis.AppState

private class Look(val id: Int, val name: String, val about: String)

private val LOOKS = listOf(
    Look(GLASS, "Vidro", "Peças foscas flutuando sobre um fundo calmo"),
    Look(ORIGINAL, "Original", "Plano, encaixado nas bordas. O mais leve"),
    Look(LIQUID, "Líquido", "Vidro transparente e ondas atrás de tudo"),
    Look(EXPRESSIVE, "Expressivo", "Blocos coloridos e cantos grandes"),
)

@Composable
fun SettingsScreen(app: AppState, nav: Nav, room: Room, about: String, icon: Painter) {
    val theme = LocalTheme.current
    val prefs = app.prefs
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(room.side, room.top, room.side, room.bottom).widthIn(max = 760.dp),
    ) {
        // O título já tem a própria margem; sai da margem da página.
        Box(Modifier.offset(x = -room.side)) { Title("Ajustes") }
        Heading("Reprodução")
        Card {
            Line(Icons.Clock, "Temporizador para dormir", if (app.sleep > 0) "Para em ${app.sleep} minutos, baixando o volume" else "Desligado") {
                Segments("Temporizador", listOf(0 to "Não", 15 to "15", 30 to "30", 60 to "60"), app.sleep, app::sleepIn)
            }
            Rule()
            Line(Icons.Zap, "Velocidade", "Vale até você mudar de novo") {
                Segments("Velocidade", listOf(0.75f to "0,75×", 1f to "1×", 1.25f to "1,25×", 1.5f to "1,5×"), prefs.rate) { app.edit(prefs.copy(rate = it)) }
            }
            Rule()
            Line(Icons.Eq, "Equalizador", app.eqName) {
                ActionButton("Abrir", { nav.face = Face.Equalizer; nav.player = !nav.split }, soft = true)
            }
        }
        Heading("Biblioteca")
        Card {
            Line(Icons.Folder, "Músicas do aparelho", if (app.scanning) "Procurando…" else (if (app.folders.size == 1) "1 pasta" else "${app.folders.size} pastas") + ", ${count(app.songs.size)}") {
                ActionButton("Procurar", app::refresh, soft = true)
            }
            Rule()
            Line(Icons.Globe, "Recursos Online", "Letras e capas que faltam no aparelho") {
                ActionButton("Abrir", { nav.go(Tab.Online) }, soft = true)
            }
        }
        Heading("Aparência")
        Card {
            Line(Icons.Palette, "Tema", "As cores acompanham a capa") {
                val now = if (prefs.autoTheme) 0 else if (prefs.dark) 2 else 1
                Segments("Tema", listOf(0 to "Automático", 1 to "Claro", 2 to "Escuro"), now) { app.edit(prefs.copy(autoTheme = it == 0, dark = if (it == 0) prefs.dark else it == 2)) }
            }
        }
        Heading("Interface")
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val across = if (maxWidth >= 600.dp) 4 else 2
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                LOOKS.chunked(across).forEach { line ->
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        line.forEach { Sample(app, it, theme.look == it.id, Modifier.weight(1f)) }
                    }
                }
            }
        }
        Heading("Sobre")
        Card { Label(about, Modifier.padding(vertical = 10.dp), size = 13.sp, color = theme.text2, lines = 14) }
        Row(Modifier.padding(start = 8.dp, top = 28.dp, end = 8.dp, bottom = 12.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
            Image(icon, null, Modifier.size(64.dp))
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Label("Prelude Player", size = 17.sp, weight = FontWeight.Bold)
                Label("Suas músicas, no seu aparelho", size = 13.sp, color = theme.text2)
            }
        }
    }
}

/** O que o Prelude pode buscar na internet, e só se a pessoa ligar. */
@Composable
fun OnlineScreen(app: AppState, nav: Nav, room: Room) {
    val online = app.online
    val prefs = app.prefs
    LaunchedEffect(app.albums) { online.count() }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(room.side, room.top, room.side, room.bottom).widthIn(max = 760.dp),
    ) {
        Box(Modifier.offset(x = -room.side)) { Title("Recursos Online") }
        Label(
            "O que está no aparelho vem sempre primeiro. O que chega da internet fica guardado no Prelude e funciona depois sem conexão. Seus arquivos de música não são alterados.",
            Modifier.padding(6.dp, 4.dp), size = 13.5.sp, color = LocalTheme.current.text2, lines = 8,
        )
        Heading("Letras")
        Card {
            Line(Icons.Lyrics, "Buscar a letra que falta", if (prefs.onlineLyrics) "Ligado: procura quando a música toca e não tem letra" else "Desligado: só as letras do aparelho", beside = true) {
                Toggle(prefs.onlineLyrics, "Buscar a letra que falta", app::onlineLyrics)
            }
            if (online.lyricsHere) {
                Rule()
                Line(Icons.Tracks, app.current?.title.orEmpty(), "A letra desta música veio da internet", beside = true) {
                    ActionButton("Tirar", app::dropLyrics, soft = true)
                }
            }
        }
        Heading("Capas de álbuns")
        Card {
            val bare = online.bare
            val title = when (bare) { null -> "Procurando álbuns sem capa…"; 0 -> "Nenhum álbum sem capa"; 1 -> "1 álbum sem capa"; else -> "$bare álbuns sem capa" }
            Line(Icons.Disc, title, online.status ?: "Procura pelo nome do álbum e do artista gravados nas músicas") {
                if (online.busy) ActionButton("Parar", online::stop, soft = true)
                else if ((bare ?: 0) > 0) ActionButton("Baixar capas", { online.covers(quiet = false) })
            }
            Rule()
            Line(Icons.History, "Baixar sozinho", "Quando aparecer um álbum novo sem capa", beside = true) {
                Toggle(prefs.onlineCovers, "Baixar capas sozinho", app::onlineCovers)
            }
        }
        Heading("De onde vem")
        Card {
            Line(Icons.Globe, "LRCLIB", "Letras, muitas delas no tempo da música. Acervo aberto, sem cadastro")
            Rule()
            Line(Icons.Globe, "MusicBrainz e Cover Art Archive", "Dados e capas de álbuns, mantidos por voluntários e pelo Internet Archive")
            Rule()
            Line(Icons.Check, "O que sai do aparelho", "Só o nome da música, do artista e do álbum. Nada sobre você, e nada enquanto estiver tudo desligado")
        }
    }
}

@Composable
private fun Card(content: @Composable ColumnScope.() -> Unit) {
    val theme = LocalTheme.current
    val shape = RoundedCornerShape(theme.cardRadius)
    Column(Modifier.fillMaxWidth().background(theme.card, shape).border(1.dp, theme.border, shape).padding(horizontal = 14.dp, vertical = 4.dp), content = content)
}

@Composable
private fun Rule() = Box(Modifier.fillMaxWidth().height(1.dp).background(LocalTheme.current.border))

/** Ícone, nome e o controle: ao lado quando cabe, embaixo quando não. */
@Composable
private fun Line(icon: ImageVector, title: String, sub: String, beside: Boolean = false, control: (@Composable () -> Unit)? = null) {
    val theme = LocalTheme.current
    @Composable
    fun Texts(modifier: Modifier) = Row(modifier.heightIn(min = 60.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        Box(Modifier.size(38.dp).background(theme.selected, CircleShape), Alignment.Center) { Glyph(icon, 19.dp, theme.text) }
        Column(Modifier.padding(vertical = 8.dp)) {
            Label(title, size = 15.sp, weight = FontWeight.SemiBold)
            Label(sub, size = 13.sp, color = theme.text2, lines = 3)
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (control == null) Texts(Modifier.fillMaxWidth())
        else if (maxWidth >= 540.dp || beside || title == "Equalizador" || title == "Músicas do aparelho" || title == "Recursos Online") Row(verticalAlignment = Alignment.CenterVertically) { Texts(Modifier.weight(1f).padding(end = 10.dp)); control() }
        else Column { Texts(Modifier.fillMaxWidth()); Box(Modifier.padding(bottom = 10.dp)) { control() } }
    }
}

@Composable
private fun <T> Segments(name: String, options: List<Pair<T, String>>, now: T, onChange: (T) -> Unit) {
    val theme = LocalTheme.current
    Row(Modifier.background(theme.selected.copy(alpha = theme.selected.alpha * 0.7f), CircleShape).padding(horizontal = 3.dp)) {
        options.forEach { (value, text) ->
            val on = value == now
            Box(
                // 48 dp de toque, 38 de desenho
                Modifier.height(48.dp).press("$name: $text", role = Role.RadioButton) { onChange(value) }.semantics { stateDescription = if (on) "Escolhido" else "" }
                    .padding(vertical = 5.dp).background(if (on) theme.dialog else Color.Transparent, CircleShape).padding(horizontal = 15.dp),
                Alignment.Center,
            ) { Label(text, size = 13.5.sp, weight = FontWeight.SemiBold, color = if (on) theme.text else theme.text2) }
        }
    }
}

/** Miniatura do visual, na cor da capa que toca. */
@Composable
private fun Sample(app: AppState, look: Look, on: Boolean, modifier: Modifier) {
    val theme = LocalTheme.current
    val paper = if (theme.dark) Color(0xFF1A1C21) else Color(0xFFF1F2F5)
    val white = if (theme.dark) Color(0x40FFFFFF) else Color(0xE0FFFFFF)
    Column(
        modifier.press("Interface ${look.name}", role = Role.RadioButton) { app.edit(app.prefs.copy(look = look.id)) }.semantics { stateDescription = if (on) "Escolhida" else "" },
        Arrangement.spacedBy(2.dp),
    ) {
        Box(Modifier.fillMaxWidth().border(2.dp, if (on) theme.text else Color.Transparent, RoundedCornerShape(24.dp)).padding(5.dp)) {
            val back = when (look.id) {
                LIQUID -> Modifier.background(Brush.linearGradient(listOf(theme.accent.copy(alpha = 0.75f), theme.accent2.copy(alpha = 0.6f))))
                ORIGINAL -> Modifier
                else -> Modifier.background(theme.accent.copy(alpha = if (look.id == GLASS) 0.22f else 0.12f))
            }
            Box(Modifier.fillMaxWidth().height(106.dp).clip(RoundedCornerShape(19.dp)).background(paper).then(back).border(1.dp, theme.border, RoundedCornerShape(19.dp))) {
                val side = if (look.id == EXPRESSIVE) Alignment.TopEnd else Alignment.TopCenter
                val round = when (look.id) { ORIGINAL -> 6.dp; EXPRESSIVE -> 16.dp; else -> 12.dp }
                Cover(app.current?.cover, 46.dp, round, Modifier.align(side).padding(top = 12.dp, end = if (look.id == EXPRESSIVE) 12.dp else 0.dp).size(46.dp))
                when (look.id) {
                    ORIGINAL -> {
                        Box(Modifier.align(Alignment.BottomCenter).padding(bottom = 25.dp).fillMaxWidth(0.8f).height(4.dp).background(theme.accent, CircleShape))
                        Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(17.dp).background(theme.dialog))
                    }
                    EXPRESSIVE -> Box(Modifier.align(Alignment.BottomStart).padding(12.dp).fillMaxWidth(0.5f).height(70.dp).background(theme.block.copy(alpha = 1f), RoundedCornerShape(14.dp)))
                    else -> {
                        Box(Modifier.align(Alignment.BottomStart).padding(start = 14.dp, bottom = 34.dp).fillMaxWidth(0.55f).height(4.dp).background(theme.accent, CircleShape))
                        val bar = Modifier.align(Alignment.BottomCenter).padding(12.dp).fillMaxWidth().height(15.dp)
                        Box(if (look.id == LIQUID) bar.background(Color(0x30FFFFFF), CircleShape).border(1.dp, Color(0x90FFFFFF), CircleShape) else bar.background(white, CircleShape))
                    }
                }
            }
        }
        Label(look.name, Modifier.padding(start = 5.dp, top = 4.dp), size = 14.5.sp, weight = FontWeight.Bold)
        Label(look.about, Modifier.padding(horizontal = 5.dp), size = 12.5.sp, color = theme.text2, lines = 3)
    }
}
