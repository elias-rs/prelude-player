package app.auralis

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.util.LruCache
import android.util.Size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import app.auralis.ui.Covers
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.Collections
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.withContext

/** Capas do MediaStore, decodificadas no tamanho da tela e com memória limitada. */
class MediaCovers(private val context: Context) : Covers {
    /** No máximo 1/8 da memória do app, contada em bytes. */
    private val cache = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 8).toInt()) {
        override fun sizeOf(key: String, value: Bitmap) = value.byteCount
    }
    private val missing: MutableSet<String> = Collections.synchronizedSet(HashSet())

    @OptIn(ExperimentalCoroutinesApi::class)
    private val decoder = Dispatchers.IO.limitedParallelism(3)

    @Composable
    override fun cover(uri: String?, size: Dp): ImageBitmap? {
        val px = with(LocalDensity.current) { size.roundToPx() }
        return image(uri, if (px <= 200) SMALL else LARGE) { it }
    }

    @Composable
    override fun ambient(uri: String?): ImageBitmap? = image(uri, SMALL) { it.to(12, 12) }

    @Composable
    private fun image(uri: String?, px: Int, shape: (Bitmap) -> Bitmap): ImageBitmap? {
        var bitmap by remember(uri, px) { mutableStateOf(uri?.let { cache.get("$px$it") }?.let(shape)?.asImageBitmap()) }
        LaunchedEffect(uri, px) {
            if (uri != null && bitmap == null) {
                bitmap = withContext(decoder) { load(uri, px)?.let(shape)?.asImageBitmap() }
            }
        }
        return bitmap
    }

    private fun load(uri: String, px: Int): Bitmap? {
        cache.get("$px$uri")?.let { return it }
        if (uri in missing) return null
        // "própria#baixada": a da internet só entra se a própria não existir.
        val own = uri.substringBefore('#')
        if (own != uri) {
            val found = load(own, px) ?: load(uri.substringAfter('#'), px)
            if (found == null) missing += uri else cache.put("$px$uri", found)
            return found
        }
        // Música sem capa, arquivo apagado ou imagem com defeito: segue sem capa.
        val bitmap = runCatching {
            val photo = Uri.parse(uri).takeIf { it.scheme == "file" }?.path
            if (photo != null) {
                BitmapFactory.decodeFile(photo)?.let { fit(it, px) }
            } else if (Build.VERSION.SDK_INT >= 29) {
                context.contentResolver.loadThumbnail(Uri.parse(uri), Size(px, px), null)
            } else {
                context.contentResolver.openInputStream(Uri.parse(uri))?.use(BitmapFactory::decodeStream)?.let { fit(it, px) }
            }
        }.getOrNull()
        if (bitmap == null) missing += uri else cache.put("$px$uri", bitmap)
        return bitmap
    }

    private fun Bitmap.to(w: Int, h: Int) = Bitmap.createScaledBitmap(this, w, h, true)

    private fun fit(b: Bitmap, px: Int): Bitmap {
        val k = px.toFloat() / maxOf(b.width, b.height)
        return if (k >= 1f) b else b.to((b.width * k).toInt().coerceAtLeast(1), (b.height * k).toInt().coerceAtLeast(1))
    }

    /** Capa quadrada de cantos redondos, no tamanho exato. Chamar fora da thread da interface. */
    fun still(uri: String?, px: Int, radius: Float): Bitmap? {
        val from = uri?.let { load(it, if (px <= SMALL) SMALL else LARGE) } ?: return null
        val plain = if (from.config == Bitmap.Config.HARDWARE) from.copy(Bitmap.Config.ARGB_8888, false) else from
        return rounded(plain, px, radius)
    }

    /** 32×32 pixels RGBA, o bastante para o Rust achar as cores. */
    fun pixels(uri: String?): ByteArray {
        val small = uri?.let { load(it, SMALL) }?.to(32, 32) ?: return ByteArray(0)
        val argb = IntArray(32 * 32)
        small.copy(Bitmap.Config.ARGB_8888, false).getPixels(argb, 0, 32, 0, 0, 32, 32)
        val out = ByteArray(argb.size * 4)
        argb.forEachIndexed { i, c ->
            out[i * 4] = (c shr 16).toByte()
            out[i * 4 + 1] = (c shr 8).toByte()
            out[i * 4 + 2] = c.toByte()
            out[i * 4 + 3] = (c ushr 24).toByte()
        }
        return out
    }

    /** Copia uma foto para a pasta do app, reduzida a 800 px, e devolve o endereço da cópia. */
    suspend fun keepPhoto(from: Uri): String? = withContext(Dispatchers.IO) {
        runCatching {
            val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            context.contentResolver.openInputStream(from)?.use { BitmapFactory.decodeStream(it, null, size) }
            // Uma foto de câmera inteira na memória seria dezenas de MB: lê já reduzida.
            val less = BitmapFactory.Options().apply { inSampleSize = maxOf(1, maxOf(size.outWidth, size.outHeight) / 1600) }
            val bitmap = context.contentResolver.openInputStream(from)?.use { BitmapFactory.decodeStream(it, null, less) } ?: return@runCatching null
            val dir = File(context.filesDir, "fotos").apply { mkdirs() }
            val file = File(dir, "foto-${System.currentTimeMillis()}.jpg")
            file.outputStream().use { fit(bitmap, 800).compress(Bitmap.CompressFormat.JPEG, 88, it) }
            Uri.fromFile(file).toString()
        }.getOrNull()
    }

    suspend fun has(uri: String): Boolean = withContext(decoder) { load(uri, SMALL) != null }

    /** Guarda uma capa baixada; `null` se os dados não forem uma imagem. */
    suspend fun keepCover(image: ByteArray): String? = withContext(Dispatchers.IO) {
        runCatching {
            val bitmap = BitmapFactory.decodeByteArray(image, 0, image.size) ?: return@runCatching null
            val dir = File(context.filesDir, "capas").apply { mkdirs() }
            val file = File(dir, "capa-${System.nanoTime()}.jpg")
            file.outputStream().use { fit(bitmap, 800).compress(Bitmap.CompressFormat.JPEG, 88, it) }
            Uri.fromFile(file).toString()
        }.getOrNull()
    }

    /** JPEG para a notificação e a tela de bloqueio. */
    suspend fun artwork(uri: String?): ByteArray? = withContext(decoder) {
        val bitmap = uri?.let { load(it, LARGE) } ?: return@withContext null
        ByteArrayOutputStream().also { fit(bitmap, 512).compress(Bitmap.CompressFormat.JPEG, 85, it) }.toByteArray()
    }

    private companion object {
        const val SMALL = 200
        const val LARGE = 1000
    }
}
