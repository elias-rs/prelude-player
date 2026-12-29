package app.auralis

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.auralis_ffi.Auralis
import uniffi.auralis_ffi.Collection
import uniffi.auralis_ffi.Colors
import uniffi.auralis_ffi.coverColors
import uniffi.auralis_ffi.Found
import uniffi.auralis_ffi.Prefs
import uniffi.auralis_ffi.QueueState
import uniffi.auralis_ffi.SleepTimer
import uniffi.auralis_ffi.Song
import uniffi.auralis_ffi.SongLyrics
import uniffi.auralis_ffi.SortOrder
import uniffi.auralis_ffi.eqReady
import uniffi.auralis_ffi.eqTranslate
import uniffi.auralis_ffi.findLyrics

/** O que o Prelude pede ao motor de áudio (libVLC no aparelho). */
interface AudioEngine {
    /** Presets de equalizador que vêm na libVLC. */
    val presets: List<EqPreset>
    fun load(song: Song, startMs: Long, play: Boolean)
    fun play()
    fun pause()
    fun seek(ms: Long)
    fun equalizer(prefs: Prefs)
    fun rate(rate: Float)
    /** Fração do volume normal: o temporizador baixa o som no fim. */
    fun volume(gain: Float)
}

/** Cores da marca: valem sem música e sem capa. */
private val BRAND: Colors by lazy { coverColors(ByteArray(0)) }

/** Ordens das listas de músicas, com o nome que aparece. */
val ORDERS = listOf(SortOrder.TITLE to "nome", SortOrder.ARTIST to "artista", SortOrder.ALBUM to "álbum")

data class EqPreset(val name: String, val preamp: Float, val bands: List<Float>)

/** Avisos do motor, sempre na thread principal. */
interface EngineEvents {
    fun onPlaying(playing: Boolean)
    fun onPosition(ms: Long, lengthMs: Long)
    fun onEnded()
    fun onFailed()
}

/** Como descobrir músicas e cores; separado para poder testar fora do Android. */
interface Source {
    suspend fun scan(): List<Found>
    suspend fun colors(song: Song): Colors
}

/**
 * Estado único do app, dono das regras de reprodução. A interface só lê e chama
 * funções; as decisões (próxima, embaralhar, playlists...) são do núcleo Rust.
 */
@Stable
class AppState(
    private val core: Auralis,
    private val engine: AudioEngine,
    private val source: Source,
    web: Web,
    private val scope: CoroutineScope,
    /** Uma tarefa por vez: as gravações em disco nunca se cruzam. */
    private val disk: CoroutineDispatcher,
) : EngineEvents {
    var songs by mutableStateOf<List<Song>>(emptyList()); private set
    var albums by mutableStateOf<List<Collection>>(emptyList()); private set
    var artists by mutableStateOf<List<Collection>>(emptyList()); private set
    var folders by mutableStateOf<List<Collection>>(emptyList()); private set
    var playlists by mutableStateOf<List<Collection>>(emptyList()); private set
    var favorites by mutableStateOf<List<Song>>(emptyList()); private set
    var searches by mutableStateOf<List<String>>(emptyList()); private set

    var queue by mutableStateOf(core.queue()); private set
    var current by mutableStateOf<Song?>(null); private set
    var playing by mutableStateOf(false); private set
    var position by mutableLongStateOf(0L); private set
    var duration by mutableLongStateOf(0L); private set
    var colors by mutableStateOf(BRAND); private set
    var lyrics by mutableStateOf<SongLyrics?>(null); private set

    var prefs by mutableStateOf(core.prefs()); private set
    var scanning by mutableStateOf(false); private set
    /** Minutos do temporizador para dormir; 0 = desligado. */
    var sleep by mutableIntStateOf(0); private set
    var ready by mutableStateOf(false); private set
    var message by mutableStateOf<String?>(null); private set
    /** O que o botão "Desfazer" do aviso faz; `null` = aviso sem botão. */
    var undo by mutableStateOf<(() -> Unit)?>(null); private set

    /** Os ajustes do Prelude e, depois, os da libVLC com o nome em português. */
    val presets by lazy {
        eqReady().map { EqPreset(it.name, it.preamp, it.bands) } +
            engine.presets.mapNotNull { p -> eqTranslate(p.name)?.let { p.copy(name = it) } }
    }

    val online = Online(core, web, scope, disk, { say(it) }, ::refresh)

    val eqName get() = if (!prefs.eqEnabled) "Desligado" else presets.firstOrNull { it.bands == prefs.eqBands }?.name ?: "Do seu jeito"

    private val listeners = mutableListOf<() -> Unit>()

    /** A sessão de mídia (notificação, fone, relógio) e o widget escutam aqui. */
    fun listen(on: () -> Unit): () -> Unit {
        listeners += on
        return { listeners -= on }
    }

    fun onPlayback() = listeners.toList().forEach { it() }

    private var extras: Job? = null
    private var toast: Job? = null
    private var failures = 0

    /** Quer tocar, mesmo que o motor ainda esteja abrindo o arquivo. */
    var wantsPlay = false; private set

    // ---------- Biblioteca ----------

    fun refresh() {
        if (scanning) return
        scanning = true
        scope.launch {
            try {
                val found = source.scan()
                withContext(disk) { core.setLibrary(found) }
                reload()
                queue = core.queue()
                val song = core.current()
                if (song?.id != current?.id) {
                    // Primeira carga (volta de onde parou) ou a faixa atual foi apagada.
                    if (song != null) load(song, if (ready) 0 else core.savedPosition(), play = false) else unload()
                } else if (song != null && song.cover != current?.cover) {
                    // A capa que faltava chegou.
                    current = song
                    colors = source.colors(song)
                    onPlayback()
                }
                ready = true
                if (prefs.onlineCovers) online.covers(quiet = true)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                say("Não consegui ler suas músicas")
            } finally {
                scanning = false
            }
        }
    }

    private suspend fun reload() {
        val all = withContext(disk) { core.allSongs() }
        songs = all
        albums = withContext(disk) { core.albums() }
        artists = withContext(disk) { core.artists() }
        folders = withContext(disk) { core.folders() }
        reloadUser()
    }

    private suspend fun reloadUser() {
        favorites = withContext(disk) { core.favorites() }
        playlists = withContext(disk) { core.playlists() }
        searches = withContext(disk) { core.searches() }
    }

    suspend fun search(query: String): List<Song> = withContext(disk) { core.search(query) }

    suspend fun songsOf(ids: List<Long>): List<Song> = withContext(disk) { core.songs(ids) }

    private fun edit(change: () -> Unit) {
        scope.launch {
            withContext(disk) { change() }
            reloadUser()
        }
    }

    fun toggleFavorite(song: Song) {
        scope.launch {
            val on = withContext(disk) { core.toggleFavorite(song.id) }
            songs = songs.map { if (it.id == song.id) it.copy(favorite = on) else it }
            if (current?.id == song.id) current = current?.copy(favorite = on)
            reloadUser()
            onPlayback() // o coração do widget
        }
    }

    fun toggleInPlaylist(list: Collection, song: Song) {
        val id = list.id ?: return
        scope.launch {
            val on = withContext(disk) { core.toggleInPlaylist(id, song.id) }
            reloadUser()
            if (on) say("Adicionada a ${list.name}") else say("Tirada de ${list.name}", ::undoPlaylists)
        }
    }

    /** Pasta, álbum ou artista inteiro; o que já está na playlist não se repete. */
    fun addToPlaylist(list: Collection, songs: List<Long>) {
        val id = list.id ?: return
        scope.launch {
            val new = withContext(disk) { core.addToPlaylist(id, songs) }
            reloadUser()
            when (new) {
                0 -> say("Já estava tudo em ${list.name}")
                1 -> say("1 música adicionada a ${list.name}", ::undoPlaylists)
                else -> say("$new músicas adicionadas a ${list.name}", ::undoPlaylists)
            }
        }
    }

    fun createPlaylist(name: String, with: List<Long>) {
        scope.launch {
            val id = withContext(disk) { core.createPlaylist(name) } ?: return@launch
            if (with.isNotEmpty()) withContext(disk) { core.addToPlaylist(id, with) }
            reloadUser()
            say(if (with.size == 1) "Adicionada a ${name.trim()}" else "Playlist criada")
        }
    }

    /** A playlist some; as músicas continuam na biblioteca. */
    fun deletePlaylist(list: Collection) {
        val id = list.id ?: return
        edit { core.deletePlaylist(id) }
        say("${list.name} foi apagada", ::undoPlaylists)
    }

    /** [id] nulo cria outra. [then] recebe a playlist já salva. */
    fun savePlaylist(id: Long?, name: String, songs: List<Long>, coverSong: Long?, photo: String?, then: (Collection) -> Unit = {}) {
        scope.launch {
            val saved = withContext(disk) { core.savePlaylist(id, name, songs, coverSong, photo) }
            reloadUser()
            playlists.firstOrNull { it.id == saved }?.let(then)
            say(if (id == null) "Playlist criada" else "Playlist salva", ::undoPlaylists)
        }
    }

    private fun undoPlaylists() = edit { core.undoPlaylists() }

    fun withSongs(ids: List<Long>, use: (List<Song>) -> Unit) {
        scope.launch { use(songsOf(ids)) }
    }
    fun rememberSearch(query: String) = edit { core.rememberSearch(query) }
    fun forgetSearch(query: String?) = edit { core.forgetSearch(query) }

    // ---------- Reprodução ----------

    fun play(ids: List<Long>, start: Int) = start(core.play(ids, start))
    fun jump(index: Int) = start(core.jump(index))
    fun next() {
        val song = core.next()
        if (song == null && current != null) say("Esta é a última música da fila")
        start(song)
    }

    /** Como em todo player: depois de 3 s, "anterior" volta ao começo da faixa. */
    fun prev() {
        if (position > 3_000) seek(0) else start(core.prev())
    }

    /** Na ordem da lista, desde a primeira. */
    fun playAll(ids: List<Long>) {
        if (ids.isEmpty()) return
        if (queue.shuffle) toggleShuffle()
        play(ids, 0)
    }

    fun shuffleAll(ids: List<Long>) {
        if (ids.isEmpty()) return
        start(core.play(ids, (0 until ids.size).random()))
        if (!queue.shuffle) toggleShuffle()
    }

    fun toggle() = if (wantsPlay) pause() else resume()

    fun resume() {
        if (current == null) {
            if (songs.isNotEmpty()) play(songs.map { it.id }, 0) else say("Nenhuma música encontrada no aparelho")
            return
        }
        failures = 0
        wantsPlay = true
        engine.play()
        onPlayback()
    }

    fun pause() {
        wantsPlay = false
        engine.pause()
        save()
        onPlayback()
    }

    fun seek(ms: Long) {
        position = ms.coerceIn(0, maxOf(duration, 0))
        engine.seek(position)
        onPlayback()
    }

    fun playNext(song: Song) {
        core.playNext(song.id)
        queue = core.queue()
        if (current == null) core.current()?.let { load(it, 0, play = false) }
        say("Toca a seguir")
        onPlayback()
    }

    fun removeFromQueue(index: Int) {
        if (core.removeFromQueue(index)) {
            queue = core.queue()
            say("Tirada da fila") {
                if (core.undoRemove()) queue = core.queue()
                onPlayback()
            }
        }
        onPlayback()
    }

    fun toggleShuffle() {
        core.toggleShuffle(System.nanoTime())
        queue = core.queue()
        onPlayback()
    }

    fun cycleRepeat() {
        core.cycleRepeat()
        queue = core.queue()
        onPlayback()
    }

    private fun start(song: Song?) {
        queue = core.queue()
        if (song != null) {
            failures = 0
            load(song, 0, play = true)
        } else {
            onPlayback()
        }
    }

    private fun load(song: Song, startMs: Long, play: Boolean) {
        val changed = song.id != current?.id
        current = song
        position = startMs
        duration = song.durationMs
        wantsPlay = play
        engine.load(song, startMs, play)
        if (changed) {
            lyrics = null
            online.newSong()
            extras?.cancel()
            extras = scope.launch {
                launch {
                    colors = source.colors(song)
                    onPlayback()
                }
                findText(song)
            }
            save()
        }
        onPlayback()
    }

    /** Primeiro a letra do aparelho; só sem ela, a da internet. */
    private suspend fun findText(song: Song) {
        val mine = withContext(disk) { findLyrics(song.uri) }
        lyrics = mine
        if (mine.lines.isEmpty()) online.lyrics(song.id, prefs.onlineLyrics)?.let { lyrics = it }
    }

    /** Liga ou desliga a busca; ligar também vale como "procure de novo". */
    fun onlineLyrics(on: Boolean) {
        edit(prefs.copy(onlineLyrics = on))
        val song = current ?: return
        if (!on || lyrics?.lines?.isNotEmpty() == true) return
        extras?.cancel()
        extras = scope.launch {
            withContext(disk) { core.retryLyrics(song.id) }
            findText(song)
        }
    }

    fun onlineCovers(on: Boolean) {
        edit(prefs.copy(onlineCovers = on))
        if (on) online.covers(quiet = true)
    }

    /** A letra baixada era de outra música. */
    fun dropLyrics() {
        val song = current ?: return
        lyrics = SongLyrics(false, emptyList())
        online.newSong()
        scope.launch(disk) { core.dropLyrics(song.id) }
        say("Letra tirada")
    }

    private fun unload() {
        engine.pause()
        extras?.cancel()
        current = null
        lyrics = null
        colors = BRAND
        wantsPlay = false
        playing = false
        position = 0
        duration = 0
        onPlayback()
    }

    override fun onPlaying(playing: Boolean) {
        this.playing = playing
        onPlayback()
    }

    override fun onPosition(ms: Long, lengthMs: Long) {
        position = ms
        if (ms > 0) failures = 0
        if (lengthMs > 0 && lengthMs != duration) {
            duration = lengthMs
            onPlayback()
        }
    }

    override fun onEnded() {
        val song = core.finished()
        queue = core.queue()
        if (song != null) {
            load(song, 0, play = true)
        } else {
            // Fim da fila sem repetição: fica no início da última, pausada.
            current?.let { load(it, 0, play = false) }
            playing = false
            save()
        }
    }

    override fun onFailed() {
        say("Não consegui tocar ${current?.title ?: "este arquivo"}")
        failures += 1
        playing = false
        // Pula arquivos com defeito, sem girar para sempre se todos falharem.
        val song = if (failures < minOf(queue.songs.size, 5)) core.next() else null
        queue = core.queue()
        if (song != null) {
            load(song, 0, play = true)
        } else {
            wantsPlay = false
            onPlayback()
        }
    }

    /** Anterior, atual e próxima, para a notificação e o fone de ouvido. */
    fun around(): List<Song> {
        val ids = queue.songs
        if (ids.isEmpty()) return emptyList()
        val n = ids.size
        return core.songs(listOf(ids[(queue.position + n - 1) % n], ids[queue.position], ids[(queue.position + 1) % n]))
    }

    // ---------- Temporizador para dormir ----------

    private val timer = SleepTimer()
    private var sleeper: Job? = null

    fun sleepIn(minutes: Int) {
        sleeper?.cancel()
        engine.volume(1f)
        timer.set(minutes, clock())
        sleep = minutes
        if (minutes == 0) return
        sleeper = scope.launch {
            while (true) {
                val gain = timer.tick(clock()) ?: break
                if (gain < 0) {
                    pause()
                    engine.volume(1f)
                    sleep = 0
                    break
                }
                engine.volume(gain)
                // Só os últimos segundos precisam de passos curtos.
                delay(if (gain < 1f) 200 else 1_000)
            }
        }
    }

    private fun clock() = System.nanoTime() / 1_000_000

    // ---------- Ajustes ----------

    private var saver: Job? = null

    fun edit(prefs: Prefs) {
        val speed = prefs.rate != this.prefs.rate
        val sound = prefs.eqEnabled != this.prefs.eqEnabled || prefs.eqPreamp != this.prefs.eqPreamp ||
            prefs.eqBands != this.prefs.eqBands
        this.prefs = prefs
        core.setPrefs(prefs)
        if (sound) engine.equalizer(prefs)
        if (speed) {
            engine.rate(prefs.rate)
            onPlayback()
        }
        // Espera a pessoa soltar o controle, para não gravar a cada passo.
        saver?.cancel()
        saver = scope.launch {
            delay(600)
            save()
        }
    }

    /** Nome, artista, álbum e de volta: vale para Músicas e Favoritas. */
    fun nextOrder() {
        val next = ORDERS[(ORDERS.indexOfFirst { it.first == prefs.order } + 1) % ORDERS.size]
        edit(prefs.copy(order = next.first))
        say("Em ordem de ${next.second}")
        scope.launch {
            songs = withContext(disk) { core.allSongs() }
            favorites = withContext(disk) { core.favorites() }
        }
    }

    fun save() {
        val at = position
        scope.launch(disk) { core.saveSession(at) }
    }

    fun say(text: String, undo: (() -> Unit)? = null) {
        toast?.cancel()
        message = text
        this.undo = undo?.let { act -> { act(); toast?.cancel(); message = null } }
        toast = scope.launch {
            // Com botão, dá tempo de ler e tocar.
            delay(if (undo != null) 4_000 else 2_200)
            message = null
        }
    }
}
