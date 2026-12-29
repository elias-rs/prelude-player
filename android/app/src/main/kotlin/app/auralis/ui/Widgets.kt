package app.auralis.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun Label(
    text: String,
    modifier: Modifier = Modifier,
    size: TextUnit = 14.sp,
    color: Color = LocalTheme.current.text,
    weight: FontWeight = FontWeight.Normal,
    align: TextAlign = TextAlign.Start,
    lines: Int = 1,
    mono: Boolean = false,
) {
    BasicText(
        text, modifier,
        style = TextStyle(
            color = color, fontSize = size, fontWeight = weight, textAlign = align,
            fontFamily = if (mono) FontFamily.Monospace else FontFamily.Default,
        ),
        maxLines = lines, overflow = TextOverflow.Ellipsis,
    )
}

@Composable
fun Glyph(icon: ImageVector, size: Dp = 24.dp, tint: Color = LocalTheme.current.text2) {
    Image(icon, null, Modifier.size(size), colorFilter = ColorFilter.tint(tint))
}

/** Toque com mola, na intensidade do visual escolhido. */
@Composable
fun Modifier.press(label: String?, enabled: Boolean = true, role: Role = Role.Button, onClick: () -> Unit): Modifier {
    val touch = remember { MutableInteractionSource() }
    val pressed by touch.collectIsPressedAsState()
    val low = LocalTheme.current.press
    val scale by animateFloatAsState(if (pressed) low else 1f, spring(dampingRatio = 0.45f, stiffness = 700f))
    return this
        .graphicsLayer { scaleX = scale; scaleY = scale }
        .semantics { if (label != null) contentDescription = label }
        .clickable(touch, indication = null, enabled = enabled, role = role, onClick = onClick)
}

/** Área de toque de 48 dp, mesmo com ícone pequeno. */
@Composable
fun IconButton(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 48.dp,
    iconSize: Dp = 24.dp,
    /** Só para o coração: usa a cor da capa. */
    active: Boolean = false,
    tint: Color? = null,
    /** Ligado: ícone forte e um ponto embaixo. */
    on: Boolean = false,
) {
    val theme = LocalTheme.current
    Box(modifier.size(size).press(label, onClick = onClick).semantics { if (on) stateDescription = "Ligado" }, Alignment.Center) {
        Glyph(icon, iconSize, tint ?: if (active) theme.accentText else if (on) theme.text else theme.text2)
        if (on) Box(Modifier.offset(y = iconSize / 2 + 6.dp).size(4.dp).background(theme.text, CircleShape))
    }
}

@Composable
fun PlayButton(playing: Boolean, onClick: () -> Unit, size: Dp = 56.dp) {
    val theme = LocalTheme.current
    val glow = theme.accent
    Box(
        Modifier.size(size)
            .press(if (playing) "Pausar" else "Tocar", onClick = onClick)
            .drawBehind {
                // Halo: um degradê sai mais barato que uma sombra desfocada.
                val r = this.size.minDimension * 0.82f
                val at = center.copy(y = center.y + 3.dp.toPx())
                drawCircle(Brush.radialGradient(0.5f to theme.accent2.copy(alpha = 0.34f), 0.75f to theme.accent2.copy(alpha = 0.1f), 1f to theme.accent2.copy(alpha = 0f), radius = r * 1.1f), r * 1.1f)
                drawCircle(Brush.radialGradient(0.55f to glow.copy(alpha = 0.5f), 0.76f to glow.copy(alpha = 0.14f), 1f to glow.copy(alpha = 0f), center = at, radius = r), r, at)
            }
            .background(theme.play, CircleShape),
        Alignment.Center,
    ) { Glyph(if (playing) Icons.Pause else Icons.Play, size * 0.44f, theme.onPlay) }
}

@Composable
fun Pill(text: String, selected: Boolean, onClick: () -> Unit, icon: ImageVector? = null) {
    val theme = LocalTheme.current
    val shape = CircleShape
    Row(
        Modifier.height(44.dp).press(null, role = Role.Tab, onClick = onClick)
            .semantics { stateDescription = if (selected) "Selecionado" else "" }
            .padding(vertical = 4.dp).clip(shape)
            .background(if (selected) theme.selected else Color.Transparent)
            .border(1.dp, if (selected) theme.border else Color.Transparent, shape)
            .padding(horizontal = 14.dp),
        Arrangement.spacedBy(7.dp), Alignment.CenterVertically,
    ) {
        if (icon != null) Glyph(icon, 15.dp, if (selected) theme.text else theme.text2)
        Label(text, size = 13.sp, weight = FontWeight.SemiBold, color = if (selected) theme.text else theme.text2)
    }
}

/** Aba da biblioteca: só o nome, com um traço embaixo da que está aberta. */
@Composable
fun TabLabel(text: String, selected: Boolean, onClick: () -> Unit) {
    val theme = LocalTheme.current
    Box(
        Modifier.height(48.dp).press(null, role = Role.Tab, onClick = onClick)
            .semantics { stateDescription = if (selected) "Selecionado" else "" }
            .then(if (theme.look == EXPRESSIVE) Modifier.padding(horizontal = 2.dp, vertical = 4.dp).background(if (selected) theme.play else theme.block, RoundedCornerShape(14.dp)).padding(horizontal = 5.dp) else Modifier)
            .drawBehind {
                if (theme.look == EXPRESSIVE || !selected) return@drawBehind
                val y = size.height - 8.5.dp.toPx()
                val pad = 11.5.dp.toPx()
                drawLine(theme.text, Offset(pad, y), Offset(size.width - pad, y), 3.dp.toPx(), StrokeCap.Round)
            }
            .padding(horizontal = 10.dp),
        Alignment.Center,
    ) { Label(text, size = 15.sp, weight = FontWeight.SemiBold, color = if (!selected) theme.text2 else if (theme.look == EXPRESSIVE) theme.onPlay else theme.text) }
}

@Composable
fun Cover(uri: String?, size: Dp, radius: Dp, modifier: Modifier = Modifier) {
    val theme = LocalTheme.current
    val image = LocalCovers.current.cover(uri, size)
    Box(modifier.clip(RoundedCornerShape(radius)).background(theme.selected), Alignment.Center) {
        if (image != null) {
            Image(image, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        } else {
            Glyph(Icons.Disc, size * 0.4f, theme.accentText)
        }
    }
}

/** De 1 a 4 capas preenchendo o quadrado inteiro. */
@Composable
fun Mosaic(covers: List<String>, size: Dp, radius: Dp, modifier: Modifier = Modifier) {
    if (covers.size < 2) {
        Cover(covers.firstOrNull(), size, radius, modifier)
        return
    }
    Row(modifier.clip(RoundedCornerShape(radius))) {
        // Em pé: 1 e 3 à esquerda, 2 e 4 à direita; com três, a última ocupa a coluna inteira.
        listOf(listOfNotNull(covers[0], if (covers.size > 3) covers[2] else null), listOfNotNull(covers[1], covers.getOrNull(3) ?: if (covers.size == 3) covers[2] else null)).forEach { side ->
            Column(Modifier.weight(1f).fillMaxHeight()) { side.forEach { Cover(it, size, 0.dp, Modifier.fillMaxWidth().weight(1f)) } }
        }
    }
}

@Composable
fun Toggle(on: Boolean, label: String, onChange: (Boolean) -> Unit) {
    val theme = LocalTheme.current
    val x by animateFloatAsState(if (on) 1f else 0f, spring(dampingRatio = 0.6f, stiffness = 500f))
    Box(
        Modifier.size(52.dp, 48.dp).semantics { stateDescription = if (on) "Ligado" else "Desligado" }
            .press(label, role = Role.Switch) { onChange(!on) },
        Alignment.Center,
    ) {
        Box(Modifier.size(46.dp, 28.dp).background(if (on) theme.play else theme.track, CircleShape)) {
            Box(
                Modifier.padding(4.dp).size(20.dp).graphicsLayer { translationX = x * 18.dp.toPx() }
                    .background(if (on) theme.onPlay else theme.text, CircleShape),
            )
        }
    }
}

@Composable
fun Field(
    value: String,
    onChange: (String) -> Unit,
    hint: String,
    icon: ImageVector,
    modifier: Modifier = Modifier,
    action: ImeAction = ImeAction.Search,
    /** Já está dentro de uma peça com fundo. */
    bare: Boolean = false,
    onDone: () -> Unit,
) {
    val theme = LocalTheme.current
    Row(
        (if (bare) modifier.fillMaxWidth().height(48.dp) else modifier.fillMaxWidth().height(48.dp).clip(CircleShape).background(theme.row).border(1.dp, theme.border, CircleShape))
            .padding(start = 16.dp, end = 4.dp),
        Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
    ) {
        Glyph(icon, 20.dp)
        Box(Modifier.weight(1f)) {
            if (value.isEmpty()) Label(hint, size = 15.sp, color = theme.text2)
            BasicTextField(
                value, onChange, Modifier.fillMaxWidth().semantics { contentDescription = hint },
                textStyle = TextStyle(color = theme.text, fontSize = 15.sp),
                cursorBrush = SolidColor(theme.accent), singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = action),
                keyboardActions = KeyboardActions { onDone() },
            )
        }
        if (value.isNotEmpty()) IconButton(Icons.Close, "Limpar", { onChange("") }, iconSize = 17.dp)
    }
}

@Composable
fun ActionButton(
    text: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: ImageVector? = null,
    /** Fundo discreto: só um botão cheio por tela. */
    soft: Boolean = false,
    large: Boolean = false,
) {
    val theme = LocalTheme.current
    val ink = if (soft) theme.text else theme.onPlay
    Row(
        // 48 dp de toque, 40 dp de desenho
        modifier.height(48.dp).press(null, onClick = onClick).padding(vertical = 4.dp)
            .background(if (soft) theme.selected else theme.play, if (theme.look == EXPRESSIVE) RoundedCornerShape(14.dp) else CircleShape).padding(horizontal = if (large) 28.dp else 18.dp),
        Arrangement.Center, Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Glyph(icon, 17.dp, ink)
            Box(Modifier.width(8.dp))
        }
        Label(text, weight = FontWeight.Bold, color = ink)
    }
}
