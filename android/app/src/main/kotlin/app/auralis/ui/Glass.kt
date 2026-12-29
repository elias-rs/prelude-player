package app.auralis.ui

import androidx.compose.foundation.border
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlin.math.ceil

/** O que passa por trás de uma peça de vidro. */
@Stable
class Behind(internal val layer: GraphicsLayer) {
    internal var origin by mutableStateOf(Offset.Zero)
    /** Muda a cada novo desenho, para o vidro se refazer junto. */
    internal var version by mutableIntStateOf(0)
}

/** O fundo da tela, atrás das listas, que são transparentes. */
val LocalScene = staticCompositionLocalOf<Behind?> { null }

@Composable
fun rememberBehind(): Behind {
    val layer = rememberGraphicsLayer()
    return remember(layer) { Behind(layer) }
}

/** Marca o conteúdo que o vidro vai desfocar. A peça de vidro não pode ficar dentro dele. */
fun Modifier.behindGlass(behind: Behind): Modifier = this
    .onGloballyPositioned { behind.origin = it.positionInRoot() }
    .graphicsLayer() // isolado: refazer o vidro não refaz a lista
    .drawWithContent {
        behind.layer.record { this@drawWithContent.drawContent() }
        Snapshot.withoutReadObservation { behind.version++ }
        drawLayer(behind.layer)
    }

enum class Glass {
    /** Barra inferior: só clara ou escura, sem nenhuma cor do que passa atrás. */
    Neutral,
    /** Mini-player: um toque da cor do álbum. */
    Tinted,
    /** Menus e avisos: mais opaco, porque cobre texto. */
    Menu,
    /** Bolha da letra, na lateral de A a Z: bem clara, com leve tom da capa. */
    Bubble,
}

/** Desfocar um quarto do tamanho dá o mesmo resultado com 1/16 dos pixels. */
private const val SMALL = 0.25f

/**
 * Peça de vidro: o conteúdo de [behind] desfocado, um véu por cima e a luz na
 * borda. Antes do Android 12, ou nos visuais sem desfoque, o véu é quase opaco.
 */
@Composable
fun Modifier.glass(behind: Behind, shape: Shape, kind: Glass): Modifier {
    val theme = LocalTheme.current
    val blurs = theme.glass && LocalPlatform.current.blurs
    val card = theme.dialog
    val veil = when (kind) {
        Glass.Neutral -> if (theme.dark) Color(0xC4202020) else Color(0xB8FFFFFF)
        Glass.Tinted -> if (theme.look == EXPRESSIVE) theme.block else if (theme.look == ORIGINAL) card else lerp(card, theme.accent, 0.13f).copy(alpha = 0.76f)
        Glass.Menu -> card.copy(alpha = 0.86f)
        Glass.Bubble -> lerp(if (theme.dark) Color(0xFF2B2E35) else Color.White, theme.accent, 0.16f).copy(alpha = 0.70f)
    }.let { if (theme.look == LIQUID && blurs) it.copy(alpha = if (kind == Glass.Menu) 0.78f else if (kind == Glass.Bubble) 0.6f else if (kind == Glass.Tinted) 0.34f else 0.5f) else it }
        .let { if (blurs) it else if (kind == Glass.Bubble) it.copy(alpha = 0.92f) else if (theme.glass) it.copy(alpha = 0.95f) else it.copy(alpha = 1f) }
    val shine = if (theme.dark) Color(0x14FFFFFF) else Color(0xA8FFFFFF)
    val edge = when {
        kind == Glass.Bubble -> SolidColor(lerp(if (theme.dark) Color(0x30FFFFFF) else Color(0xC0FFFFFF), theme.accent.copy(alpha = 0.6f), 0.26f))
        theme.look == EXPRESSIVE -> SolidColor(Color.Transparent)
        theme.look == LIQUID -> Brush.linearGradient(0f to Color(0xC8FFFFFF), 0.45f to Color(0x28FFFFFF), 1f to Color(0x80FFFFFF))
        !theme.glass -> Brush.verticalGradient(listOf(theme.border, theme.border))
        theme.dark -> Brush.verticalGradient(0f to Color(0x38FFFFFF), 0.3f to Color(0x14FFFFFF), 1f to Color(0x14FFFFFF))
        else -> Brush.verticalGradient(0f to Color.White, 0.4f to Color(0x1C000000), 1f to Color(0x1C000000))
    }
    val blurred = rememberGraphicsLayer()
    // O menu cobre a tela inteira, que já traz o fundo
    val scene = if (kind == Glass.Menu) null else LocalScene.current
    val filter = remember(kind) {
        ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(if (kind == Glass.Neutral) 0f else 1.7f) })
    }
    val at = remember { mutableStateOf(Offset.Zero) }
    return this
        .onGloballyPositioned { at.value = it.positionInRoot() }
        .graphicsLayer(shape = shape, clip = true)
        .drawBehind {
            // A lista é transparente: sem esta base, o texto nítido apareceria sob o desfocado
            if (blurs || kind == Glass.Bubble) drawRect(theme.surface)
            if (blurs) {
                scene?.version
                behind.version // lido de propósito: redesenha quando o fundo muda
                val radius = 22.dp.toPx() * SMALL
                blurred.renderEffect = BlurEffect(radius, radius, TileMode.Clamp)
                blurred.colorFilter = filter
                val from = behind.origin - at.value
                blurred.record(size = IntSize(ceil(size.width * SMALL).toInt(), ceil(size.height * SMALL).toInt())) {
                    scale(SMALL, Offset.Zero) {
                        scene?.let { (it.origin - at.value).let { o -> translate(o.x, o.y) { drawLayer(it.layer) } } }
                        translate(from.x, from.y) { drawLayer(behind.layer) }
                    }
                }
                scale(1 / SMALL, Offset.Zero) { drawLayer(blurred) }
            }
            drawRect(veil)
            if (kind == Glass.Bubble) {
                // Um reflexo suave no alto e a borda um pouco mais clara
                val white = if (theme.dark) 0.35f else 0.9f
                val spot = Offset(center.x - 3.7.dp.toPx(), center.y - 18.dp.toPx())
                drawCircle(Brush.radialGradient(listOf(Color.White.copy(alpha = white), Color.White.copy(alpha = 0f)), spot, 22.dp.toPx()), 22.dp.toPx(), spot)
                val rim = if (theme.dark) 0.15f else 0.62f
                drawRect(Brush.radialGradient(0.52f to Color.White.copy(alpha = 0f), 1f to Color.White.copy(alpha = rim), center = center, radius = 45.dp.toPx()))
            } else if (theme.glass) drawRect(Brush.verticalGradient(0f to shine, 0.42f to shine.copy(alpha = 0f)))
        }
        .border(1.dp, edge, shape)
}
