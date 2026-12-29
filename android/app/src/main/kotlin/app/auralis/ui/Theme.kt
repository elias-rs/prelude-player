package app.auralis.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import uniffi.auralis_ffi.Colors

const val ORIGINAL = 0
const val GLASS = 2
const val EXPRESSIVE = 3
const val LIQUID = 4

/** Tokens do Prelude: os mesmos valores de theme.slint, no app de PC. */
@Immutable
data class Theme(
    val dark: Boolean,
    /** ORIGINAL, GLASS, EXPRESSIVE ou LIQUID. Só o material muda, nunca a posição das coisas. */
    val look: Int,
    val accent: Color,
    val accent2: Color,
    /** Os 4 tons da capa, um por onda. */
    val tones: List<Color>,
    /** Contorno da gota, na cor dela. */
    val rim: Color,
    /** A cor da capa em textos e ícones, já ajustada para leitura no núcleo. */
    val accentText: Color,
) {
    /** Visuais com peças de vidro. */
    val glass get() = look == GLASS || look == LIQUID
    private val paper = if (dark) Color(0xFF1A1C21) else Color(0xFFF1F2F5)
    val surface = if (look == EXPRESSIVE) lerp(paper, accent, 0.05f) else paper
    /** Expressivo: linhas, cartões e peças são blocos opacos com um toque da capa. */
    val block = lerp(if (dark) Color(0xFF24262B) else Color.White, accent, 0.07f)
    /** Barras de navegação: neutras em todos os visuais. */
    val bar = when (look) {
        ORIGINAL, EXPRESSIVE -> if (dark) Color(0xFF222325) else Color.White
        LIQUID -> if (dark) Color(0x96161616) else Color(0xA6FFFFFF)
        else -> if (dark) Color(0xD9202020) else Color(0xD9FFFFFF)
    }
    val dialog = if (dark) Color(0xFF26292F) else Color(0xFFFFFFFF)
    val text = if (dark) Color(0xFFF3F4F6) else Color(0xFF14161B)
    val text2 = if (dark) Color(0xFFB2B7C2) else Color(0xFF535966)
    val text3 = if (dark) Color(0xFF9BA1AE) else Color(0xFF5F6573)
    val border = if (dark) Color(0x24FFFFFF) else Color(0x260F172A)
    val row = if (dark) Color(0x0AFFFFFF) else Color(0x0A0F172A)
    val track = if (dark) Color(0x33FFFFFF) else Color(0x290F172A)
    /** Item ativo da navegação: neutro, sem a cor da capa. */
    val selected = if (dark) Color(0x24FFFFFF) else Color(0x1414161B)
    /** A música que toca. */
    val current = accent.copy(alpha = 0.17f)
    val clear = accent.copy(alpha = 0f)
    /** Cartões de Ajustes e campos. */
    val card = if (look == EXPRESSIVE) block else dialog.copy(alpha = if (look == ORIGINAL) 1f else 0.74f)

    /** Cor fixa pelo tema; a capa entra só como brilho em volta do botão. */
    val play = text
    val onPlay = surface

    /** Peças flutuantes (mini player, navegação, painéis). */
    val panel: Brush = when {
        look == EXPRESSIVE -> block.let { Brush.verticalGradient(listOf(it, it)) }
        look == LIQUID -> Brush.verticalGradient(
            if (dark) listOf(Color(0x33FFFFFF), Color(0x14FFFFFF)) else listOf(Color(0xB0FFFFFF), Color(0x70FFFFFF)),
        )
        look == ORIGINAL -> dialog.let { Brush.verticalGradient(listOf(it, it)) }
        dark -> Brush.verticalGradient(
            listOf(Color(0x24FFFFFF).compositeOver(Color(0xF026292F)), Color(0xF026292F)),
        )
        else -> Brush.verticalGradient(listOf(Color(0xFAFFFFFF), Color(0xF0F4F6FA)))
    }

    val artRadius: Dp = if (look == ORIGINAL) 14.dp else if (look == EXPRESSIVE) 40.dp else 30.dp
    val cardRadius: Dp = if (look == ORIGINAL) 14.dp else if (look == EXPRESSIVE) 28.dp else 26.dp
    val rowRadius: Dp = if (look == ORIGINAL) 8.dp else 16.dp
    val press: Float = if (look == ORIGINAL) 0.97f else 0.92f
}

/** Quem carrega as capas; no aparelho é o MediaStore, com cache. */
interface Covers {
    /** Capa pronta, ou `null` enquanto carrega e quando não existe. */
    @Composable
    fun cover(uri: String?, size: Dp): ImageBitmap?

    /** Versão minúscula: ampliada, vira um desfoque sem custo de GPU. */
    @Composable
    fun ambient(uri: String?): ImageBitmap?
}

// A cor muda aos poucos a cada faixa: só quem lê o tema é redesenhado.
val LocalTheme = compositionLocalOf<Theme> { error("sem tema") }
val LocalCovers = staticCompositionLocalOf<Covers> { error("sem capas") }

@Composable
fun AuralisTheme(dark: Boolean, saved: Int, colors: Colors, covers: Covers, platform: Platform, content: @Composable () -> Unit) {
    // Os dois "Blur" antigos viraram o Vidro.
    val look = if (saved == 1 || saved !in 0..LIQUID) GLASS else saved
    val accent by animateColorAsState(Color(colors.main.toLong()), tween(700))
    val accent2 by animateColorAsState(Color(colors.second.toLong()), tween(700))
    val tones = colors.tones.map { animateColorAsState(Color(it.toLong()), tween(700)).value } // sempre 4
    val rim by animateColorAsState(Color((if (dark) colors.rimDark else colors.rimLight).toLong()), tween(700))
    val text by animateColorAsState(Color((if (dark) colors.textDark else colors.textLight).toLong()), tween(700))
    val theme = remember(dark, look, accent, accent2, tones, rim, text) { Theme(dark, look, accent, accent2, tones, rim, text) }
    CompositionLocalProvider(LocalTheme provides theme, LocalCovers provides covers, LocalPlatform provides platform, content = content)
}
