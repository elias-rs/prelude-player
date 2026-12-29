package app.auralis.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableFloatState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.PI
import kotlin.math.acos
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.tan

// A mesma conta de crates/auralis-core/src/wave.rs. Mudou lá, mude aqui.

/** Raio da cabeça em relação à altura da barra. */
private const val HEAD = 0.29f

/** Espessura do contorno em relação à altura da barra. */
private const val RIM = 0.06f

/** Player minimizado: altura do fio dentro da barra e sua grossura. */
private const val LINE_Y = 0.76f
private const val LINE = 3f

/** Comprimento do afunilamento, em raios. */
private const val NECK = 6f
private const val STEPS = 64
private const val TAU = (2 * PI).toFloat()

private class Ripple(
    val length: Float,
    /** dp por segundo, para a direita. */
    val speed: Float,
    val height: Float,
    val phase: Float,
    /** Trecho da música em que a camada surge aos poucos. */
    val from: Float,
    val to: Float,
    val alpha: Float,
)

/** Na ordem em que surgem ao longo da música; o desenho vai da última para a primeira. */
private val RIPPLES = arrayOf(
    Ripple(118f, 40f, 1.12f, 0.0f, 0.00f, 0.06f, 0.62f),
    Ripple(164f, 29f, 1.38f, 1.9f, 0.06f, 0.28f, 0.62f),
    Ripple(92f, 52f, 1.00f, 3.7f, 0.26f, 0.52f, 0.62f),
    Ripple(138f, 21f, 1.26f, 5.1f, 0.48f, 0.78f, 0.50f),
)

private fun smooth(a: Float, b: Float, x: Float): Float {
    val t = ((x - a) / (b - a)).coerceIn(0f, 1f)
    return t * t * (3 - 2 * t)
}

/** Centro horizontal da cabeça da gota. */
internal fun headX(w: Float, h: Float, progress: Float): Float {
    val r = h * HEAD
    return r + progress.coerceIn(0f, 1f) * max(w - 2 * r, 0f)
}

/** O inverso de [headX]: posição do dedo para progresso de 0 a 1. */
internal fun progressAt(x: Float, w: Float, h: Float): Float {
    val r = h * HEAD
    val span = w - 2 * r
    return if (span > 0 && x.isFinite()) ((x - r) / span).coerceIn(0f, 1f) else 0f
}

/** Desenha as camadas num [path] reaproveitado, já em pixels (`k` = pixels por dp). */
private class Drop {
    val path = Path()
    private val top = FloatArray(STEPS + 1)
    private val bot = FloatArray(STEPS + 1)

    fun ripple(r: Ripple, w: Float, h: Float, progress: Float, seconds: Float, amp: Float, bare: Boolean, k: Float) {
        val r0 = h * HEAD
        val cy = if (bare) h * LINE_Y else h / 2
        val c = if (bare) max(progress * w, 0.01f) else headX(w, h, progress)
        // Barras largas têm ondas mais longas.
        val wide = (w / 320f).coerceIn(0.8f, 1.5f)
        val f = TAU / (r.length * wide)
        val phase = f * r.speed * wide * seconds - r.phase
        // Surge aos poucos, cresce ao longo da música e respira devagar.
        val breathe = 0.8f + 0.2f * sin(seconds * 0.9f + r.phase * 2)
        val height = ((cy - 1.5f) * amp * r.height * smooth(r.from, r.to, progress) * (0.72f + 0.28f * progress) * breathe).coerceIn(0f, cy - 1)
        val end = if (bare) min(c * 0.35f, 60f) else r0 * 4
        val echo = if (bare) 0f else 0.42f
        for (i in 0..STEPS) {
            val x = c * i / STEPS
            val grow = 0.5f + 0.5f * (x / c) // menor ao nascer, cheia ao chegar perto da gota
            val edge = smooth(0f, min(c * 0.35f, 70f), x) * smooth(0f, end, c - x)
            val size = height * grow * edge
            top[i] = cy - 0.4f - hill(f * x - phase) * size
            bot[i] = cy + 0.4f + hill(f * x - phase - 2.1f) * echo * size // reflexo, atrasado
        }
        start(c, k)
        finish(c, k)
    }

    /** Colina macia: nunca faz bico. */
    private fun hill(angle: Float): Float = (0.5f + 0.5f * sin(angle)).let { it * it }

    /** A gota inteira: cauda + cabeça. [rim]: a mesma gota, um pouco maior, para o contorno. */
    fun core(w: Float, h: Float, progress: Float, grab: Float, rim: Boolean, k: Float) {
        val r0 = h * HEAD
        val cy = h / 2
        val c = headX(w, h, progress)
        val neck = c - min(r0 * NECK, c)
        for (i in 0..STEPS) {
            // O contorno some atrás da cauda e só aparece em volta da cabeça.
            val thick = (0.5f + (r0 * 0.3f - 0.5f) * (neck * i / STEPS / c)) * if (rim) 0.6f else 1f
            top[i] = cy - thick
            bot[i] = cy + thick
        }
        start(neck, k)
        head(c, cy, r0 * (1 + 0.16f * grab) + if (rim) max(h * RIM, 1.4f) else 0f, neck, k)
        finish(neck, k)
    }

    private fun start(end: Float, k: Float) {
        val step = end / STEPS * k
        path.rewind()
        path.moveTo(0f, top[0] * k)
        for (i in 1..STEPS) {
            path.quadraticTo((i - 1) * step, top[i - 1] * k, (i - 0.5f) * step, (top[i - 1] + top[i]) / 2 * k)
        }
        path.lineTo(end * k, top[STEPS] * k)
    }

    private fun finish(end: Float, k: Float) {
        val step = end / STEPS * k
        for (i in STEPS downTo 1) {
            path.quadraticTo(i * step, bot[i] * k, (i - 0.5f) * step, (bot[i - 1] + bot[i]) / 2 * k)
        }
        path.close()
    }

    /** Pescoço, volta da cabeça e pescoço de novo, sempre pela tangente (sem quinas). */
    private fun head(c: Float, cy: Float, r: Float, neck: Float, k: Float) {
        val len = c - neck
        // Tangente de um ponto ao círculo; no início da música vira um círculo limpo.
        val open = 0.86f * acos(min(r / max(len, 0.01f), 1f))
        val a0 = PI.toFloat() + open
        val a1 = 3 * PI.toFloat() - open
        fun x(a: Float) = c + r * cos(a)
        fun y(a: Float) = cy + r * sin(a)
        fun cubic(x1: Float, y1: Float, x2: Float, y2: Float, x3: Float, y3: Float) =
            path.cubicTo(x1 * k, y1 * k, x2 * k, y2 * k, x3 * k, y3 * k)
        val pull = len * 0.42f
        cubic(neck + len * 0.3f, top[STEPS], x(a0) + sin(a0) * pull, y(a0) - cos(a0) * pull, x(a0), y(a0))
        val step = (a1 - a0) / 4
        val q = 4f / 3f * tan(step / 4) * r
        for (i in 0 until 4) {
            val u = a0 + step * i
            val v = u + step
            cubic(x(u) - sin(u) * q, y(u) + cos(u) * q, x(v) + sin(v) * q, y(v) - cos(v) * q, x(v), y(v))
        }
        cubic(x(a1) - sin(a1) * pull, y(a1) + cos(a1) * pull, neck + len * 0.3f, bot[STEPS], neck, bot[STEPS])
    }
}

/**
 * A barra de progresso: uma gota só, reta, com a cabeça à direita. A cabeça é o
 * tempo atual, a cauda é o que já tocou e as ondas atrás dela a empurram.
 *
 * A posição e a fase só são lidas ao desenhar: a animação não recompõe nada e
 * para por completo na pausa. Sem [onSeek] é o player minimizado: só as ondas
 * sobre um fio, sem gota nem contorno, para não parecer um controle.
 */
@Composable
fun Wave(
    progress: () -> Float,
    playing: Boolean,
    modifier: Modifier = Modifier,
    height: Dp = 32.dp,
    /** Posição sob o dedo enquanto a gota é arrastada; -1 = solta. */
    scrub: MutableFloatState = remember { mutableFloatStateOf(-1f) },
    /** Texto do balão para um ponto da música. */
    time: (Float) -> String = { "" },
    enabled: Boolean = true,
    onSeek: ((Float) -> Unit)? = null,
) {
    val theme = LocalTheme.current
    val touch = enabled && onSeek != null
    val bare = onSeek == null
    var seconds by remember { mutableFloatStateOf(8f) }
    val held by remember(scrub) { derivedStateOf { scrub.floatValue >= 0f } }
    val amp by animateFloatAsState(if (playing) 1f else 0.08f, spring(stiffness = 60f))
    val grab by animateFloatAsState(if (held) 1f else 0f, spring(stiffness = 600f))
    val seek by rememberUpdatedState(onSeek)
    val at by rememberUpdatedState(progress)
    fun shown() = (if (held) scrub.floatValue else at()).let { if (it.isFinite()) it.coerceIn(0f, 1f) else 0f }

    LaunchedEffect(playing) {
        // Quem desliga as animações no Android vê a gota andar com as ondas paradas.
        if (!playing || coroutineContext[MotionDurationScale]?.scaleFactor == 0f) return@LaunchedEffect
        var last = withFrameNanos { it }
        while (true) {
            withFrameNanos { now ->
                // 30 quadros por segundo bastam para um movimento lento e poupam bateria.
                if (now - last < 32_000_000) return@withFrameNanos
                // Recomeça no início da música, quando ainda não há ondas.
                seconds = if (seconds > 60f && at() < 0.002f) 0f else seconds + min((now - last) / 1e9f, 0.1f)
                last = now
            }
        }
    }

    val drop = remember { Drop() }
    Box(modifier.fillMaxWidth()) {
        Canvas(
            // A área de toque é maior que o desenho.
            Modifier.fillMaxWidth().height(if (onSeek != null) max(height.value + 16f, 48f).dp else height)
                .semantics {
                    contentDescription = if (onSeek != null) "Posição na música" else "Andamento da música"
                    progressBarRangeInfo = ProgressBarRangeInfo(progress().coerceIn(0f, 1f), 0f..1f)
                    if (touch) setProgress { seek?.invoke(it.coerceIn(0f, 1f)); true }
                }
                .then(
                    if (!touch) Modifier else Modifier.pointerInput(height) {
                        // Toque ou arraste na horizontal; na vertical o gesto passa para a tela.
                        awaitEachGesture {
                            val down = awaitFirstDown()
                            fun point(x: Float) = progressAt(x / density, size.width / density, height.value)
                            try {
                                val start = awaitHorizontalTouchSlopOrCancellation(down.id) { change, _ ->
                                    change.consume()
                                    scrub.floatValue = point(change.position.x)
                                }
                                if (start != null) {
                                    val done = horizontalDrag(start.id) { it.consume(); scrub.floatValue = point(it.position.x) }
                                    if (done) seek?.invoke(scrub.floatValue)
                                } else if (currentEvent.changes.all { !it.pressed && !it.isConsumed }) {
                                    seek?.invoke(point(down.position.x))
                                }
                            } finally {
                                scrub.floatValue = -1f
                            }
                        }
                    },
                ),
        ) {
            // As contas são em dp, para a onda ter a mesma forma em qualquer tela.
            val w = size.width / density
            val h = height.value
            if (w <= 2 * h * HEAD) return@Canvas
            val p = shown()
            val head = Offset(if (bare) p * size.width else headX(w, h, p) * density, center.y + if (bare) (LINE_Y - 0.5f) * h * density else 0f)
            // Trilho: só o que ainda falta tocar
            val end = size.width - LINE / 2 * density
            val rest = head.x + if (bare) 6 * density else 0f
            if (rest < end) drawLine(theme.track, Offset(rest, head.y), Offset(end, head.y), LINE * density, StrokeCap.Round)
            drawContext.canvas.save()
            drawContext.canvas.translate(0f, center.y - h / 2 * density)
            for (i in RIPPLES.indices.reversed()) {
                drop.ripple(RIPPLES[i], w, h, p, seconds, amp, bare, density)
                drawPath(drop.path, theme.tones[i], RIPPLES[i].alpha)
            }
            if (!bare) {
                // O brilho respira devagar e cresce enquanto a gota é segurada.
                val glow = h * (0.72f + 0.05f * sin(seconds * 1.6f) * amp + 0.16f * grab) * density
                val at = Offset(head.x, h / 2 * density)
                drawCircle(
                    Brush.radialGradient(
                        0.3f to theme.accent.copy(alpha = 0.8f), 0.6f to theme.accent.copy(alpha = 0.3f),
                        0.8f to theme.accent.copy(alpha = 0.09f), 1f to theme.accent.copy(alpha = 0f), center = at, radius = glow,
                    ),
                    glow, at,
                )
                drop.core(w, h, p, grab, true, density)
                drawPath(drop.path, theme.rim)
                drop.core(w, h, p, grab, false, density)
                drawPath(drop.path, theme.accent)
            }
            drawContext.canvas.restore()
            if (bare && head.x > 0f) {
                val r = min(LINE / 2 * density, head.x / 2)
                drawLine(theme.accent, Offset(r, head.y), Offset(head.x - r, head.y), 2 * r, StrokeCap.Round)
            }
        }
        // Balão com o tempo, só enquanto a gota está segurada
        if (held && onSeek != null) {
            Box(
                Modifier.layout { measurable, limits ->
                    val balloon = measurable.measure(limits.copy(minWidth = 0, minHeight = 0))
                    layout(0, 0) {
                        val x = headX(limits.maxWidth / density, height.value, shown()) * density
                        balloon.place((x - balloon.width / 2f).roundToInt(), -balloon.height)
                    }
                }.background(theme.text, CircleShape).padding(10.dp, 5.dp),
            ) {
                Label(time(scrub.floatValue), size = 13.sp, weight = FontWeight.Bold, color = theme.surface)
            }
        }
    }
}
