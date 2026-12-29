package app.auralis

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.auralis_ffi.Auralis
import uniffi.auralis_ffi.BareAlbum
import uniffi.auralis_ffi.SongLyrics
import uniffi.auralis_ffi.albumCovers
import uniffi.auralis_ffi.albumSearches

/** Resposta de um site. */
sealed interface Answer {
    class Body(val bytes: ByteArray) : Answer
    /** O site respondeu que não tem. */
    data object Missing : Answer
    /** Respondeu, mas está cheio de pedidos. */
    data object Busy : Answer
    data object Offline : Answer
}

/** Internet e imagens; separado para poder testar fora do Android. */
interface Web {
    suspend fun get(url: String): Answer
    suspend fun hasCover(uri: String): Boolean
    /** Guarda a imagem na pasta do app; `null` se não for uma imagem. */
    suspend fun keepCover(image: ByteArray): String?
}

/**
 * Recursos Online: letras (LRCLIB) e capas (MusicBrainz e Cover Art Archive).
 * Tudo o que é do aparelho vem antes, e nenhum arquivo de música é alterado.
 */
@Stable
class Online(
    private val core: Auralis,
    private val web: Web,
    private val scope: CoroutineScope,
    private val disk: CoroutineDispatcher,
    private val say: (String) -> Unit,
    /** Chegaram capas: reler a biblioteca. */
    private val dressed: () -> Unit,
) {
    /** O que dizer no lugar da letra enquanto ela não vem, ou se não veio. */
    var note by mutableStateOf<String?>(null); private set
    /** A letra na tela veio da internet. */
    var lyricsHere by mutableStateOf(false); private set

    var busy by mutableStateOf(false); private set
    var status by mutableStateOf<String?>(null); private set
    /** Álbuns sem capa; `null` = ainda não contei. */
    var bare by mutableStateOf<Int?>(null); private set
    private var job: Job? = null

    // ---------- letras ----------

    fun newSong() {
        note = null
        lyricsHere = false
    }

    /** Para a música que não tem letra no aparelho. Some junto com a música. */
    suspend fun lyrics(id: Long, allowed: Boolean): SongLyrics? {
        withContext(disk) { core.savedLyrics(id) }?.let { lyricsHere = true; return it }
        if (!allowed) return null
        val urls = withContext(disk) { core.lyricsSearches(id) }.ifEmpty { return null }
        delay(800) // quem passa músicas depressa não precisa da letra de cada uma
        note = "Procurando a letra na internet…"
        var found: SongLyrics? = null
        for (url in urls) {
            when (val answer = web.get(url)) {
                is Answer.Body -> found = withContext(disk) { core.lyricsAnswer(id, answer.bytes) }
                Answer.Missing -> Unit
                Answer.Busy -> { note = "O lrclib.net está ocupado agora."; return null }
                Answer.Offline -> { note = "Sem resposta de lrclib.net. Confira a internet."; return null }
            }
            if (found != null) break
        }
        if (found == null) withContext(disk) { core.dropLyrics(id) }
        lyricsHere = found != null
        note = if (found == null) "Também não encontrei na internet." else null
        return found
    }

    // ---------- capas ----------

    private suspend fun missing(fresh: Boolean): List<BareAlbum> {
        val all = withContext(disk) { core.bareAlbums(fresh) }
        return all.filter { album -> album.covers.none { web.hasCover(it) } }
    }

    fun count() {
        if (!busy) scope.launch { bare = missing(false).size }
    }

    /** [quiet]: pula os já procurados há pouco e não avisa no fim. */
    fun covers(quiet: Boolean, only: String? = null) {
        if (busy) return
        busy = true
        status = "Procurando…"
        job = scope.launch {
            var got = 0
            var offline = false
            var waiting = 0
            var skipped = 0
            var silent = 0
            try {
                val list = missing(quiet).filter { only == null || it.album == only }
                for ((i, album) in list.withIndex()) {
                    if (i > 0) delay(1_200) // o MusicBrainz pede um pedido por segundo
                    val answer = cover(album)
                    silent = if (answer == Answer.Offline) silent + 1 else 0
                    when (answer) {
                        is String -> { got++; waiting = 0; withContext(disk) { core.coverAnswer(album.key, answer) } }
                        Answer.Missing -> { waiting = 0; withContext(disk) { core.coverAnswer(album.key, null) } }
                        // Ocupado agora não é ocupado sempre: segue com os outros antes de desistir.
                        Answer.Busy -> { skipped++; if (++waiting == 3) break }
                        // Uma falha pode ser um tropeço da rede; duas seguidas, não.
                        else -> { skipped++; if (silent == 2 || list.size == 1) { offline = true; break } }
                    }
                    status = "${i + 1} de ${list.size} · ${if (got == 1) "1 encontrada" else "$got encontradas"}"
                }
                val text = when {
                    offline -> "Sem resposta do MusicBrainz. Confira a internet."
                    got == 0 && skipped > 0 -> "O MusicBrainz não respondeu agora. Tente daqui a alguns minutos."
                    skipped > 0 -> "${if (got == 1) "1 capa nova" else "$got capas novas"}. O site não respondeu a tudo: tente o resto daqui a pouco"
                    got == 0 -> "Nenhuma capa nova encontrada"
                    got == 1 -> "1 capa nova"
                    else -> "$got capas novas"
                }
                status = text
                if (!quiet) say(text)
            } finally {
                busy = false
                if (got > 0) dressed()
                count()
            }
        }
    }

    fun stop() {
        job?.cancel()
        status = "Parado"
    }

    /** O endereço da imagem guardada, ou por que ela não veio. */
    private suspend fun cover(album: BareAlbum): Any {
        val tried = HashSet<String>()
        for ((i, search) in albumSearches(album).withIndex()) {
            if (i > 0) delay(1_200)
            val body = when (val answer = web.get(search)) {
                is Answer.Body -> answer.bytes
                Answer.Missing -> continue
                else -> return answer
            }
            for (url in albumCovers(body, album).filter(tried::add)) {
                when (val answer = web.get(url)) {
                    is Answer.Body -> web.keepCover(answer.bytes)?.let { return it }
                    Answer.Missing -> Unit
                    Answer.Busy, Answer.Offline -> return answer
                }
            }
        }
        return Answer.Missing
    }
}
