package app.auralis

import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.auralis_ffi.userAgent

/** Só HTTPS, só leitura, sem cookies e sem nada que identifique a pessoa. */
class AndroidWeb(private val covers: MediaCovers) : Web {
    override suspend fun hasCover(uri: String) = covers.has(uri)
    override suspend fun keepCover(image: ByteArray) = covers.keepCover(image)

    /** Os sites são de voluntários e às vezes estão ocupados: tenta mais algumas vezes. */
    override suspend fun get(url: String): Answer {
        for (wait in listOf(1_500L, 3_000L, 5_000L, 0L)) {
            withContext(Dispatchers.IO) { once(url) }?.let { return it }
            if (wait > 0) delay(wait)
        }
        return Answer.Busy
    }

    /** `null` = ocupado. */
    private fun once(from: String): Answer? {
        var url = from
        repeat(6) {
            val link = URL(url).openConnection() as HttpURLConnection
            try {
                link.instanceFollowRedirects = false // o Android não segue de um protocolo para outro
                link.connectTimeout = 10_000
                link.readTimeout = 15_000
                link.setRequestProperty("User-Agent", userAgent())
                val code = link.responseCode
                when {
                    code == 200 -> return Answer.Body(link.inputStream.use(::read) ?: return Answer.Missing)
                    code in 300..399 -> {
                        val to = link.getHeaderField("Location") ?: return Answer.Missing
                        url = URL(URL(url), to).toString().replaceFirst("http://", "https://")
                        if (!url.startsWith("https://")) return Answer.Missing
                    }
                    code == 429 || code >= 500 -> return null
                    else -> return Answer.Missing
                }
            } catch (e: IOException) {
                return Answer.Offline
            } finally {
                link.disconnect()
            }
        }
        return Answer.Missing
    }

    /** Uma resposta maior que isso não é capa nem letra. */
    private fun read(from: java.io.InputStream): ByteArray? {
        val out = java.io.ByteArrayOutputStream()
        val part = ByteArray(16 * 1024)
        while (true) {
            val n = from.read(part)
            if (n < 0) return out.toByteArray()
            out.write(part, 0, n)
            if (out.size() > 12 * 1024 * 1024) return null
        }
    }
}
