package app.auralis.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.Density
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.coerceAtMost
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.auralis_ffi.letterIndex

private const val LETTERS = "#ABCDEFGHIJKLMNOPQRSTUVWXYZ"

/**
 * Índice de A a Z, por cima da lista: toque ou deslize para saltar.
 * [letters] é a letra de cada linha da lista, depois das [skip] primeiras; [onLit] recebe a que deve brilhar.
 */
@Composable
fun BoxScope.LetterRail(letters: List<String>, list: LazyListState, bottom: Dp, behind: Behind, skip: Int = 0, perRow: Int = 1, onLit: (String?) -> Unit) {
    val target = remember(letters) { letterIndex(letters) }
    if (target.size != LETTERS.length) return
    val theme = LocalTheme.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val lit by rememberUpdatedState(onLit)
    // Posição do dedo contada em letras: 0 é o meio do "#".
    var finger by remember { mutableFloatStateOf(0f) }
    var chosen by remember { mutableIntStateOf(-1) }
    var held by remember { mutableStateOf(false) }
    val pull by animateFloatAsState(if (held) 1f else 0f, tween(if (held) 120 else 260))
    // A letra da lista que está no alto da tela.
    val here by remember(letters) { derivedStateOf { LETTERS.indexOf(letters.getOrElse((list.firstVisibleItemIndex - skip).coerceAtLeast(0) * perRow) { "" }) } }

    fun go(i: Int) {
        val row = target[i]
        lit(letters[row])
        scope.launch { list.scrollToItem(if (row == 0) 0 else row / perRow + skip) }
    }
    LaunchedEffect(held, chosen) {
        if (!held && chosen >= 0) {
            delay(480)
            chosen = -1
            lit(null)
        }
    }

    BoxWithConstraints(Modifier.align(Alignment.CenterEnd).width(26.dp).fillMaxHeight().padding(top = 4.dp, bottom = bottom), Alignment.Center) {
        val step = (maxHeight / LETTERS.length).coerceAtMost(17.dp)
        val density = LocalDensity.current
        val font = with(density) { (step * 0.62f).toSp() }
        val stepPx = with(density) { step.toPx() }
        Column(
            LocalPlatform.current.keepGestures(Modifier.fillMaxWidth()).pointerInput(target, stepPx) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    var last = -1
                    fun at(y: Float) {
                        finger = (y / stepPx - 0.5f).coerceIn(0f, LETTERS.length - 1f)
                        val i = finger.roundToInt()
                        if (i != last) {
                            last = i
                            chosen = i
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            go(i)
                        }
                    }
                    down.consume()
                    at(down.position.y)
                    held = true
                    try {
                        while (true) {
                            val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                            if (!change.pressed) break
                            change.consume()
                            at(change.position.y)
                        }
                    } finally {
                        held = false
                    }
                }
            },
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            LETTERS.forEachIndexed { i, letter ->
                Box(
                    Modifier.fillMaxWidth().height(step)
                        .graphicsLayer {
                            // As vizinhas do dedo se afastam e crescem, como uma onda.
                            val d = max(0f, 1f - abs(i - finger) / 4f) * pull
                            translationX = -16.dp.toPx() * d
                            scaleX = 1f + 0.3f * d
                            scaleY = scaleX
                        }
                        .clearAndSetSemantics {
                            role = Role.Button
                            contentDescription = if (i == 0) "Ir para números e símbolos" else "Ir para a letra $letter"
                            onClick { go(i); chosen = i; true }
                        },
                    Alignment.Center,
                ) {
                    val on = if (held) i == chosen else i == here
                    Label(letter.toString(), size = font, weight = FontWeight.Bold, color = if (on) theme.text else theme.text2)
                }
            }
        }
        if (pull > 0.01f && chosen >= 0) {
            // A bolha ao lado do dedo, com a ponta virada para as letras
            Box(
                Modifier.align(Alignment.TopCenter)
                    .offset { IntOffset(-71.dp.roundToPx(), ((maxHeight - step * LETTERS.length) / 2 + step / 2 - BUBBLE / 2).roundToPx() + (finger * stepPx).roundToInt()) }
                    .requiredSize(BUBBLE).graphicsLayer { alpha = pull; scaleX = 0.5f + 0.5f * pull; scaleY = scaleX }
                    .glass(behind, Drip, Glass.Bubble)
                    .clearAndSetSemantics {},
                Alignment.Center,
            ) {
                Label(LETTERS[chosen].toString(), size = with(density) { 27.dp.toSp() }, weight = FontWeight.Medium)
            }
        }
    }
}

/** Espaço da bolha: 64 dp de gota e a folga para a ponta. */
private val BUBBLE = 84.dp

/** Gota de 64 dp com a ponta, arredondada, para a direita. */
private object Drip : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        val side = with(density) { 64.dp.toPx() }
        val at = (size.width - side) / 2
        val round = CornerRadius(side / 2)
        val path = Path().apply {
            addRoundRect(RoundRect(at, at, at + side, at + side, round, round, CornerRadius(side * 0.14f), round))
            // Gira o canto de baixo à direita até ele apontar para as letras.
            transform(Matrix().apply {
                translate(size.width / 2, size.height / 2)
                rotateZ(-45f)
                translate(-size.width / 2, -size.height / 2)
            })
        }
        return Outline.Generic(path)
    }
}
