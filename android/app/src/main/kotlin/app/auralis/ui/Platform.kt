package app.auralis.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap

/** O pouco que só o Android sabe fazer; separado para testar as telas no PC. */
interface Platform {
    /** Economia de bateria ligada: o fundo vivo para. */
    @Composable
    fun saving(): Boolean

    /** O sistema sabe desfocar (Android 12 em diante). */
    val blurs: Boolean

    /** Imagem pequena refeita a cada quadro, sem alocar outra. */
    fun canvas(width: Int, height: Int): PixelImage

    /** A dobra do aparelho, enquanto ele está meio aberto. */
    @Composable
    fun fold(): Fold?

    /** Escolhe uma foto e a copia para a pasta do app; devolve o endereço dela. */
    @Composable
    fun photoPicker(onPicked: (String) -> Unit): () -> Unit

    /** Impede que o "voltar" da borda dispute o dedo com a barra de letras. */
    fun keepGestures(modifier: Modifier): Modifier
}

fun interface PixelImage {
    /** [rgba] tem 4 bytes por pixel, linha a linha. */
    fun put(rgba: ByteArray): ImageBitmap
}

val LocalPlatform = staticCompositionLocalOf<Platform> { error("sem plataforma") }
