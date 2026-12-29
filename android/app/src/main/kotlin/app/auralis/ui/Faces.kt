package app.auralis.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import app.auralis.AppState
import kotlin.coroutines.coroutineContext
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import uniffi.auralis_ffi.Song
import uniffi.auralis_ffi.formatTime
import uniffi.auralis_ffi.paintBackdrop

/** O que ocupa o palco do player, sempre no mesmo lugar. */
enum class Face { Cover, Queue, Lyrics, Equalizer }

private val EASE = CubicBezierEasing(0.2f, 0.8f, 0.2f, 1f)

/** O fundo vivo: 48 x 72 pixels pintados em Rust; ampliar já desfoca. */
@Composable
fun Backdrop(
    app: AppState, face: Face, modifier: Modifier = Modifier,
    /** Atrás das listas (visual Líquido): mais fraco e com menos quadros, para poupar bateria. */
    calm: Boolean = false,
) {
    val theme = LocalTheme.current
    val platform = LocalPlatform.current
    val saving = platform.saving()
    val canvas = remember { platform.canvas(48, 72) }
    // Só anda com a música tocando; por isso mora fora do laço.
    val seconds = remember { mutableFloatStateOf(6f) }
    var frame by remember { mutableStateOf<ImageBitmap?>(null) }
    val strength by animateFloatAsState(if (calm) 0.62f else if (face == Face.Cover) 1f else 0.42f, tween(500))
    fun paint() {
        frame = canvas.put(paintBackdrop(seconds.floatValue, theme.accent.toArgb().toUInt(), theme.accent2.toArgb().toUInt(), theme.dark))
    }
    val draw by rememberUpdatedState(::paint)
    // Parado, ele ainda acompanha a troca de cores e de tema.
    LaunchedEffect(theme.accent, theme.accent2, theme.dark) { paint() }
    LaunchedEffect(app.playing, saving) {
        if (!app.playing || saving || coroutineContext[MotionDurationScale]?.scaleFactor == 0f) return@LaunchedEffect
        var last = withFrameNanos { it }
        while (true) {
            withFrameNanos { now ->
                // 30 quadros por segundo bastam para um movimento lento.
                if (now - last >= if (calm) 80_000_000 else 32_000_000) {
                    seconds.floatValue += min((now - last) / 1e9f, 0.1f)
                    last = now
                    draw()
                }
            }
        }
    }
    Canvas(modifier.fillMaxSize().background(theme.surface)) {
        frame?.let {
            drawImage(
                it, dstSize = IntSize(size.width.roundToInt(), size.height.roundToInt()),
                alpha = strength, filterQuality = FilterQuality.High,
            )
        }
    }
}

/** Troca a face no lugar da capa; título, barra e botões não se mexem. */
@Composable
fun Stage(app: AppState, face: Face, modifier: Modifier = Modifier, cover: Dp = 460.dp) {
    AnimatedContent(
        face, modifier, contentAlignment = Alignment.Center,
        transitionSpec = {
            (fadeIn(tween(420, easing = EASE)) + scaleIn(tween(420, easing = EASE), 0.95f) togetherWith
                fadeOut(tween(200)) + scaleOut(tween(420, easing = EASE), 0.95f)) using SizeTransform(clip = false)
        },
    ) {
        Box(Modifier.fillMaxSize(), Alignment.Center) {
            when (it) {
                Face.Cover -> CoverFace(app, cover)
                Face.Queue -> QueueFace(app)
                Face.Lyrics -> LyricsFace(app)
                Face.Equalizer -> EqualizerFace(app)
            }
        }
    }
}

@Composable
private fun CoverFace(app: AppState, most: Dp) {
    val theme = LocalTheme.current
    val scale by animateFloatAsState(if (app.playing) 1f else 0.95f, tween(500, easing = CubicBezierEasing(0.3f, 1.5f, 0.5f, 1f)))
    BoxWithConstraints(Modifier.fillMaxSize(), Alignment.Center) {
        val side = min(min(maxWidth - 36.dp, maxHeight - 20.dp), most)
        if (side < 40.dp) return@BoxWithConstraints
        Box(
            Modifier.size(side).graphicsLayer { scaleX = scale; scaleY = scale; clip = false }.drawBehind {
                // Brilho na cor do álbum: um degradê, sem custo de desfoque.
                val r = size.width * 0.82f
                drawCircle(
                    Brush.radialGradient(0.5f to theme.accent.copy(alpha = 0.42f), 1f to theme.accent.copy(alpha = 0f), center = center, radius = r), r,
                )
            },
        ) {
            AnimatedContent(app.current?.cover, transitionSpec = { fadeIn(tween(320)) togetherWith fadeOut(tween(320)) }) {
                Cover(it, side, theme.artRadius, Modifier.size(side))
            }
        }
    }
}

// ---------- Fila ----------

@Composable
private fun QueueFace(app: AppState) {
    val theme = LocalTheme.current
    val queue = app.queue
    var songs by remember { mutableStateOf<List<Song>>(emptyList()) }
    LaunchedEffect(queue.songs) { songs = app.songsOf(queue.songs) }
    val list = rememberLazyListState()
    var placed by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Label("Fila", Modifier.weight(1f), size = 17.sp, weight = FontWeight.Bold)
            if (queue.songs.isNotEmpty()) Label("${queue.position + 1} de ${queue.songs.size}", size = 13.sp, color = theme.text2)
        }
        if (queue.songs.isEmpty()) {
            Box(Modifier.fillMaxSize(), Alignment.Center) { Label("A fila está vazia", color = theme.text2) }
            return
        }
        LaunchedEffect(songs.isNotEmpty()) {
            if (songs.isEmpty() || placed) return@LaunchedEffect
            // Abre já na música que toca, no meio da lista.
            placed = true
            list.scrollToItem(queue.position)
            val room = list.layoutInfo.viewportSize.height
            val row = list.layoutInfo.visibleItemsInfo.firstOrNull()?.size ?: 0
            list.scrollToItem(queue.position, -((room - row) / 2).coerceAtLeast(0))
        }
        LazyColumn(Modifier.fillMaxSize(), list) {
            itemsIndexed(songs) { i, song ->
                val now = i == queue.position
                Row(
                    Modifier.fillMaxWidth().height(60.dp).press(null) { app.jump(i) }
                        .background(if (now) theme.current else theme.clear, RoundedCornerShape(16.dp)).padding(start = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Cover(song.cover, 48.dp, 11.dp, Modifier.size(48.dp))
                    Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                        Label(song.title, size = 15.sp, weight = FontWeight.SemiBold, color = if (now) theme.accentText else theme.text)
                        Label(song.artist, size = 13.sp, color = theme.text2)
                    }
                    if (now) {
                        Bars(app.playing)
                    } else {
                        Label(formatTime(song.durationMs), size = 13.sp, color = theme.text2)
                        IconButton(Icons.Close, "Tirar ${song.title} da fila", { app.removeFromQueue(i) }, iconSize = 17.dp)
                    }
                }
            }
        }
    }
}

/** Três barrinhas na música que toca. Só se mexem com o som. */
@Composable
internal fun Bars(playing: Boolean) {
    val theme = LocalTheme.current
    var beat by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(playing) {
        if (!playing || coroutineContext[MotionDurationScale]?.scaleFactor == 0f) return@LaunchedEffect
        var last = withFrameNanos { it }
        while (true) withFrameNanos { if (it - last >= 32_000_000) { beat += (it - last) / 1e9f; last = it } }
    }
    Canvas(Modifier.padding(horizontal = 14.dp).size(15.dp, 14.dp)) {
        for (i in 0..2) {
            val h = size.height * (if (playing) 0.35f + 0.65f * kotlin.math.abs(sin(beat * 1.85f + i * 1.08f)) else 0.35f)
            val x = (1.5f + i * 6f).dp.toPx()
            val half = 1.5.dp.toPx()
            drawLine(theme.accentText, Offset(x, size.height - half), Offset(x, (size.height - h + half).coerceAtMost(size.height - half)), 3.dp.toPx(), StrokeCap.Round)
        }
    }
}

// ---------- Letra ----------

@Composable
private fun LyricsFace(app: AppState) {
    val theme = LocalTheme.current
    val lyrics = app.lyrics
    if (lyrics == null || lyrics.lines.isEmpty()) {
        val note = app.online.note
        Column(Modifier.padding(horizontal = 24.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
            Label(
                if (lyrics == null) "Procurando letra…" else "Sem letra para esta música.\n" + (note ?: "Grave a letra no arquivo ou ponha um .lrc ao lado dele."),
                color = theme.text2, align = TextAlign.Center, lines = 5,
            )
            if (lyrics != null && !app.prefs.onlineLyrics) ActionButton("Procurar na internet", { app.onlineLyrics(true) }, icon = Icons.Globe, soft = true)
        }
        return
    }
    if (!lyrics.synced) {
        Column(Modifier.fillMaxSize().verticalScroll(remember(lyrics) { androidx.compose.foundation.ScrollState(0) }).padding(16.dp, 12.dp)) {
            lyrics.lines.forEach {
                Label(it.text.ifEmpty { " " }, Modifier.fillMaxWidth().padding(vertical = 6.dp), size = 17.sp, weight = FontWeight.SemiBold, align = TextAlign.Center, lines = 6)
            }
        }
        return
    }
    val line by remember(lyrics) { derivedStateOf { lyrics.lines.indexOfLast { it.atMs <= app.position } } }
    BoxWithConstraints(Modifier.fillMaxSize(), Alignment.Center) {
        val gap = (maxHeight * 0.06f).coerceIn(8.dp, 32.dp)
        val lines = if (maxHeight < 260.dp) 2 else 4
        AnimatedContent(
            line, contentAlignment = Alignment.Center,
            transitionSpec = {
                val rise = tween<androidx.compose.ui.unit.IntOffset>(500, easing = EASE)
                (fadeIn(tween(500, easing = EASE)) + slideInVertically(rise) { it / 10 } togetherWith
                    fadeOut(tween(180)) + slideOutVertically(rise) { -it / 10 }) using SizeTransform(clip = false)
            },
        ) { at ->
            Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp), Arrangement.spacedBy(gap), Alignment.CenterHorizontally) {
                for (i in at - 1..at + 1) {
                    val item = lyrics.lines.getOrNull(i)
                    val now = i == at
                    Label(
                        item?.text?.ifEmpty { "♪" } ?: if (now) "♪" else " ",
                        Modifier.fillMaxWidth()
                            // Tocar no verso anterior ou no próximo leva a música até ele.
                            .then(if (item != null && !now) Modifier.press(null) { app.seek(item.atMs) } else Modifier)
                            .graphicsLayer {
                                if (!now) { alpha = 0.5f; scaleX = 0.86f; scaleY = 0.86f }
                            }
                            // Antes do Android 12 o desfoque não existe e é ignorado.
                            .then(if (now) Modifier else Modifier.blur(2.2.dp, BlurredEdgeTreatment.Unbounded)),
                        size = 26.sp, weight = FontWeight.Bold, align = TextAlign.Center, lines = lines,
                    )
                }
            }
        }
    }
}

// ---------- Equalizador ----------

private val BANDS = listOf("31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k")

@Composable
private fun EqualizerFace(app: AppState) {
    val prefs = app.prefs
    Column(Modifier.fillMaxSize(), Arrangement.spacedBy(6.dp, Alignment.CenterVertically)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Label("Equalizador", Modifier.weight(1f), size = 17.sp, weight = FontWeight.Bold)
            Toggle(prefs.eqEnabled, "Equalizador") { app.edit(prefs.copy(eqEnabled = it)) }
        }
        Row(Modifier.horizontalScroll(rememberScrollState())) {
            app.presets.forEach { p ->
                Pill(p.name, prefs.eqEnabled && prefs.eqBands == p.bands, { app.edit(prefs.copy(eqEnabled = true, eqPreamp = p.preamp, eqBands = p.bands)) })
            }
        }
        Row(Modifier.fillMaxWidth().weight(1f, fill = false).heightIn(max = 216.dp).fillMaxHeight(), Arrangement.SpaceBetween) {
            Band("Geral", "Volume geral", prefs.eqPreamp, prefs.eqEnabled, Modifier.weight(1f)) { app.edit(app.prefs.copy(eqEnabled = true, eqPreamp = it)) }
            prefs.eqBands.forEachIndexed { i, v ->
                val name = BANDS.getOrElse(i) { "" }
                Band(name, "$name hertz", v, prefs.eqEnabled, Modifier.weight(1f)) { new ->
                    val now = app.prefs
                    app.edit(now.copy(eqEnabled = true, eqBands = now.eqBands.toMutableList().also { it[i] = new }))
                }
            }
        }
    }
}

/** Uma faixa: a gota da barra de tempo, em pé. De -12 a +12 dB. */
@Composable
private fun Band(label: String, name: String, value: Float, on: Boolean, modifier: Modifier, onChange: (Float) -> Unit) {
    val theme = LocalTheme.current
    val change by rememberUpdatedState(onChange)
    val drop = remember { Path() }
    Column(modifier.fillMaxHeight(), Arrangement.spacedBy(4.dp), Alignment.CenterHorizontally) {
        Canvas(
            Modifier.weight(1f).fillMaxWidth()
                .semantics {
                    contentDescription = "$name: ${value.roundToInt()} decibéis"
                    progressBarRangeInfo = ProgressBarRangeInfo(value.coerceIn(-12f, 12f), -12f..12f, 23)
                    setProgress { change(it.roundToInt().toFloat().coerceIn(-12f, 12f)); true }
                }
                .pointerInput(Unit) {
                    fun at(y: Float) {
                        val pad = 9.dp.toPx()
                        change(((0.5f - (y - pad) / (size.height - 2 * pad)) * 24f).roundToInt().toFloat().coerceIn(-12f, 12f))
                    }
                    detectVerticalDragGestures(onDragStart = { at(it.y) }) { event, _ -> event.consume(); at(event.position.y) }
                }
                .pointerInput(Unit) { detectTapGestures(onDoubleTap = { change(0f) }) },
        ) {
            val k = density
            val cx = center.x
            val h = size.height
            val pad = 9 * k
            val y = pad + (0.5f - value.coerceIn(-12f, 12f) / 24f) * (h - 2 * pad)
            val color = if (on) theme.accent else theme.text3.copy(alpha = 0.6f)
            drawLine(theme.track, Offset(cx, 2 * k), Offset(cx, h - 2 * k), 3 * k, StrokeCap.Round)
            // Cauda afinando até a base; a cabeça redonda por cima
            val top = y + 2 * k
            val len = h - top
            drop.rewind()
            drop.moveTo(cx - 7.6f * k, top)
            drop.lineTo(cx + 7.6f * k, top)
            drop.cubicTo(cx + 5 * k, top + len * 0.2f, cx + 1.6f * k, top + len * 0.42f, cx + 0.4f * k, h)
            drop.lineTo(cx - 0.4f * k, h)
            drop.cubicTo(cx - 1.6f * k, top + len * 0.42f, cx - 5 * k, top + len * 0.2f, cx - 7.6f * k, top)
            drop.close()
            if (on) drawPath(drop, color) else drawPath(drop, theme.text3)
            drawCircle(if (on) color else theme.text3, 8 * k, Offset(cx, y))
        }
        val v = value.roundToInt()
        Label(if (v > 0) "+$v" else "$v", size = 12.sp, weight = FontWeight.Bold)
        Label(label, size = 12.sp, color = theme.text2)
    }
}
