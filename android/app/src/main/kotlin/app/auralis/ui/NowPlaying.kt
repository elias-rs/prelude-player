package app.auralis.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.FloatState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.auralis.AppState
import uniffi.auralis_ffi.RepeatMode
import uniffi.auralis_ffi.formatTime

/** Atrás da biblioteca: fundo calmo e parado, dois degradês nas cores da capa. */
@Composable
fun Ambient(app: AppState) {
    val theme = LocalTheme.current
    Box(Modifier.fillMaxSize().background(theme.surface)) {
        if (!theme.glass) return@Box
        // A própria capa, quase invisível, tira o ar de cor chapada.
        val image = LocalCovers.current.ambient(app.current?.cover)
        AnimatedContent(image, transitionSpec = { fadeIn(tween(480)) togetherWith fadeOut(tween(480)) }) {
            if (it != null) {
                Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, filterQuality = FilterQuality.High, alpha = 0.07f)
            }
        }
        Canvas(Modifier.fillMaxSize()) {
            fun glow(color: Color, alpha: Float, x: Float, y: Float) {
                val at = Offset(size.width * x, size.height * y)
                val r = size.height * 0.5f
                drawRect(Brush.radialGradient(0f to color.copy(alpha = alpha), 0.4f to color.copy(alpha = alpha * 0.55f), 1f to color.copy(alpha = 0f), center = at, radius = r))
            }
            glow(theme.accent, 0.13f, 0.18f, 0f)
            glow(theme.accent2, 0.10f, 1f, 0.22f)
        }
    }
}

fun AppState.progress() = if (duration > 0) position.toFloat() / duration else 0f

/** Onde o player está: celular, painel ao lado da biblioteca ou tela cheia do tablet. */
enum class Place { Phone, Panel, Full }

/**
 * O player. No meio, o palco: capa, fila, letra ou equalizador. Tudo em volta
 * (título, barra e botões) fica no mesmo lugar em qualquer face.
 */
@Composable
fun NowPlaying(app: AppState, nav: Nav, place: Place, onClose: (() -> Unit)?) {
    val fold = LocalFold.current
    BoxWithConstraints(Modifier.fillMaxSize(), Alignment.TopCenter) {
        val short = maxHeight < 480.dp && maxWidth > maxHeight
        val wide = maxWidth > maxHeight
        val book = fold?.vertical == true && place != Place.Panel
        val pad = if (place == Place.Full) 34.dp else 10.dp
        when {
            // Meio dobrado como mesa: a face em cima, os controles embaixo.
            fold?.vertical == false && !short -> Column(Modifier.fillMaxSize().padding(horizontal = pad), horizontalAlignment = Alignment.CenterHorizontally) {
                Column(Modifier.weight(1f).widthIn(max = 640.dp)) {
                    Header(app, nav, place, onClose)
                    Stage(app, nav.face, Modifier.fillMaxWidth().weight(1f))
                }
                Spacer(Modifier.height(HINGE))
                Column(Modifier.weight(1f).widthIn(max = 560.dp), Arrangement.Center) { Deck(app, nav) }
            }
            // Meio dobrado como livro, celular deitado, ou tablet com uma face aberta: duas colunas.
            book || short || place == Place.Full && wide && nav.face != Face.Cover -> Column(Modifier.fillMaxSize().padding(horizontal = pad)) {
                Header(app, nav, place, onClose)
                Row(Modifier.weight(1f).padding(bottom = if (short) 0.dp else 20.dp), Arrangement.spacedBy(if (book) HINGE else if (short) 16.dp else 56.dp)) {
                    if (short) {
                        Stage(app, nav.face, Modifier.weight(1f).fillMaxHeight())
                        Column(Modifier.weight(1f).fillMaxHeight(), Arrangement.Center) { Deck(app, nav) }
                    } else {
                        Column(Modifier.weight(1f).fillMaxHeight(), Arrangement.Center, Alignment.CenterHorizontally) {
                            Stage(app, if (book) nav.face else Face.Cover, Modifier.fillMaxWidth().weight(1f, fill = false).heightIn(max = if (book) 2000.dp else 380.dp), cover = 340.dp)
                            if (!book) Deck(app, nav, Modifier.widthIn(max = 470.dp))
                        }
                        if (book) Column(Modifier.weight(1f).fillMaxHeight(), Arrangement.Center) { Deck(app, nav) }
                        else Stage(app, nav.face, Modifier.weight(1f).fillMaxHeight().padding(vertical = 24.dp))
                    }
                }
            }
            else -> Column(Modifier.fillMaxSize().padding(horizontal = pad), Arrangement.Center, Alignment.CenterHorizontally) {
                Header(app, nav, place, onClose)
                if (place == Place.Full) {
                    val cover = if (wide) 340.dp else 440.dp
                    Column(Modifier.weight(1f).widthIn(max = 560.dp).padding(bottom = 20.dp), Arrangement.Center, Alignment.CenterHorizontally) {
                        val open = nav.face != Face.Cover
                        Stage(app, nav.face, Modifier.fillMaxWidth().weight(1f, fill = open).heightIn(max = if (open) 900.dp else cover + 44.dp), cover)
                        Deck(app, nav, Modifier.widthIn(max = 470.dp))
                    }
                } else {
                    Stage(app, nav.face, Modifier.widthIn(max = 560.dp).fillMaxWidth().weight(1f).padding(vertical = 6.dp))
                    Deck(app, nav, Modifier.widthIn(max = 560.dp))
                }
            }
        }
    }
}

@Composable
private fun Header(app: AppState, nav: Nav, place: Place, onClose: (() -> Unit)?) {
    val panel = place == Place.Panel
    val side = if (panel) Alignment.Start else Alignment.CenterHorizontally
    Row(Modifier.fillMaxWidth().height(56.dp), verticalAlignment = Alignment.CenterVertically) {
        if (onClose != null) IconButton(Icons.Down, "Recolher", onClose)
        Column(Modifier.weight(1f).padding(start = if (panel) 14.dp else 0.dp), horizontalAlignment = side) {
            Label("Tocando de", size = 12.sp, color = LocalTheme.current.text2)
            Label(app.current?.album.orEmpty(), size = 14.sp, weight = FontWeight.SemiBold)
        }
        FaceButton(nav, Face.Equalizer, Icons.Eq, "Equalizador")
        if (panel) IconButton(Icons.Expand, "Abrir em tela cheia", { nav.player = true }, iconSize = 21.dp)
    }
}

/** Título, barra de tempo e botões. */
@Composable
private fun Deck(app: AppState, nav: Nav, modifier: Modifier = Modifier) {
    val theme = LocalTheme.current
    val block = if (theme.look == EXPRESSIVE) Modifier.background(theme.selected, RoundedCornerShape(16.dp)) else Modifier
    val song = app.current
    Column(modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(Icons.Plus, "Adicionar à playlist", { song?.let(nav::addTo) })
            AnimatedContent(song, Modifier.weight(1f), transitionSpec = { fadeIn(tween(260)) togetherWith fadeOut(tween(180)) }, contentKey = { it?.id }) {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(3.dp), Alignment.CenterHorizontally) {
                    Label(it?.title ?: "Nada tocando", size = 21.sp, weight = FontWeight.Bold, align = TextAlign.Center)
                    Label(it?.artist ?: "Escolha uma música", size = 15.sp, color = theme.text2, align = TextAlign.Center)
                }
            }
            IconButton(
                if (song?.favorite == true) Icons.HeartFill else Icons.Heart, "Favoritar",
                { song?.let(app::toggleFavorite) }, active = song?.favorite == true,
            )
        }
        Column(Modifier.padding(horizontal = 14.dp)) {
            val scrub = remember { mutableFloatStateOf(-1f) }
            Wave(
                app::progress, app.playing, scrub = scrub, enabled = song != null,
                time = { formatTime((it * app.duration).toLong()) },
            ) { app.seek((it * app.duration).toLong()) }
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                Elapsed(app, scrub)
                Label(formatTime(app.duration), size = 13.sp, color = theme.text2)
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 8.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            IconButton(Icons.Shuffle, if (app.queue.shuffle) "Embaralhar: ligado" else "Embaralhar: desligado", app::toggleShuffle, on = app.queue.shuffle)
            IconButton(Icons.Prev, "Anterior", app::prev, block, iconSize = 27.dp, tint = theme.text)
            PlayButton(app.playing, app::toggle)
            IconButton(Icons.Next, "Próxima", app::next, block, iconSize = 27.dp, tint = theme.text)
            val (icon, label) = when (app.queue.repeat) {
                RepeatMode.ALL -> Icons.Repeat to "Repetir todas"
                RepeatMode.ONE -> Icons.RepeatOne to "Repetir uma música"
                RepeatMode.OFF -> Icons.RepeatOff to "Repetição desligada"
            }
            IconButton(icon, label, app::cycleRepeat, on = app.queue.repeat != RepeatMode.OFF)
        }
        Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            FaceButton(nav, Face.Lyrics, Icons.Lyrics, "Letra")
            FaceButton(nav, Face.Queue, Icons.Queue, "Fila")
        }
    }
}

/** Mostra uma face no lugar da capa; tocado de novo, sempre volta para a capa. */
@Composable
private fun FaceButton(nav: Nav, face: Face, icon: ImageVector, name: String) {
    val open = nav.face == face
    IconButton(icon, if (open) "Voltar para a capa" else name, { nav.toggle(face) }, on = open)
}

/** Só este texto é refeito a cada segundo, não a tela. */
@Composable
private fun Elapsed(app: AppState, scrub: FloatState) {
    // Durante o arraste, o tempo segue o dedo.
    val seconds by remember(app) {
        derivedStateOf {
            val at = scrub.floatValue
            (if (at >= 0f) (at * app.duration).toLong() else app.position) / 1000
        }
    }
    Label(formatTime(seconds * 1000), size = 13.sp, color = LocalTheme.current.text2)
}
