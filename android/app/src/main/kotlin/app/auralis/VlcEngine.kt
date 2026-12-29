package app.auralis

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import androidx.core.content.ContextCompat
import java.io.File
import org.videolan.libvlc.LibVLC
import org.videolan.libvlc.Media
import org.videolan.libvlc.MediaPlayer
import uniffi.auralis_ffi.Prefs
import uniffi.auralis_ffi.SmoothEq
import uniffi.auralis_ffi.Song

/** A libVLC do Android: codecs, saída de áudio e equalizador. Só na thread principal. */
class VlcEngine(private val context: Context) : AudioEngine {
    private lateinit var app: AppState
    /**
     * O Android toca a 48 kHz e quase toda música é de 44,1 kHz: a libVLC converte sempre.
     * Sem escolher o SoX, ela usa um conversor que só repete amostras, e isso se ouve como
     * chiado e estalos.
     */
    private val vlc by lazy { LibVLC(context, arrayListOf("--no-video", "--audio-resampler=soxr")) }
    private val player by lazy { MediaPlayer(vlc) }

    /** Faixa escolhida que ainda não foi aberta: abrir só ao tocar poupa bateria. */
    private var pending: Pair<Song, Long>? = null
    private var turn = 0

    override val presets: List<EqPreset> by lazy {
        List(MediaPlayer.Equalizer.getPresetCount()) { i ->
            val eq = MediaPlayer.Equalizer.createFromPreset(i)
            EqPreset(MediaPlayer.Equalizer.getPresetName(i), eq.preAmp, List(MediaPlayer.Equalizer.getBandCount(), eq::getAmp))
        }
    }

    fun attach(state: AppState) {
        app = state
    }

    override fun load(song: Song, startMs: Long, play: Boolean) {
        turn++ // avisos da faixa anterior deixam de valer
        pending = song to startMs
        if (play) {
            play()
        } else {
            if (player.isPlaying) player.pause()
            silent()
        }
    }

    override fun play() {
        if (!focus()) {
            app.say("Outro app está usando o som")
            app.pause()
            return
        }
        val next = pending
        if (next == null) {
            player.play()
            return
        }
        pending = null
        open(next.first, next.second)
    }

    private fun open(song: Song, startMs: Long) {
        val mine = turn
        var opened = false
        player.setEventListener { event ->
            if (mine != turn) return@setEventListener
            when (event.type) {
                MediaPlayer.Event.Playing -> { wake.acquire(); app.onPlaying(true) }
                MediaPlayer.Event.Paused -> silent()
                MediaPlayer.Event.LengthChanged -> { opened = true; app.onPosition(app.position, event.lengthChanged) }
                MediaPlayer.Event.TimeChanged -> { opened = true; app.onPosition(event.timeChanged, player.length) }
                // Para arquivo que não abre, a libVLC 3 às vezes avisa "fim" em vez de "erro".
                MediaPlayer.Event.EndReached -> { silent(); if (opened) app.onEnded() else app.onFailed() }
                MediaPlayer.Event.EncounteredError -> { silent(); app.onFailed() }
            }
        }
        val media = Media(vlc, Uri.fromFile(File(song.uri)))
        if (startMs > 0) media.addOption(":start-time=${startMs / 1000.0}")
        player.media = media
        media.release() // o player guarda a própria referência
        if (!fitted) fit()
        player.rate = app.prefs.rate
        player.play()
    }

    override fun pause() {
        resumeLater = false
        if (player.isPlaying) player.pause()
        silent()
    }

    override fun seek(ms: Long) {
        val next = pending
        if (next != null) pending = next.first to ms else player.setTime(ms)
    }

    // ---------- Equalizador ----------

    /** Nasce depois do player, quando a libVLC já está carregada. */
    private val smooth by lazy { player.let { SmoothEq() } }
    private var fitted = false
    private val main = Handler(Looper.getMainLooper())

    override fun equalizer(prefs: Prefs) {
        smooth.go(prefs.eqEnabled, prefs.eqPreamp, prefs.eqBands)
        // Sem música aberta, open() já começa com o ajuste novo.
        if (!fitted) return
        main.removeCallbacks(glide)
        main.post(glide)
    }

    /** Um passo por vez, com a música tocando: os filtros não são refeitos. */
    private val glide = object : Runnable {
        override fun run() {
            val moving = smooth.step()
            val heard = smooth.apply(player.instance)
            if (moving) main.postDelayed(this, smooth.stepMs()) else if (!heard) fit()
        }
    }

    /** Põe o filtro no lugar. Com som, faz um breve engasgo: só na primeira música. */
    private fun fit() {
        if (!fitted) {
            app.prefs.let { smooth.go(it.eqEnabled, it.eqPreamp, it.eqBands) }
            while (smooth.step()) Unit
        }
        fitted = true
        val now = smooth.now()
        val eq = MediaPlayer.Equalizer.create()
        eq.setPreAmp(now[0])
        for (i in 0 until minOf(MediaPlayer.Equalizer.getBandCount(), now.size - 1)) eq.setAmp(i, now[i + 1])
        player.setEqualizer(eq)
    }

    override fun rate(rate: Float) {
        // Sem música aberta não há o que mudar: open() aplica a velocidade.
        if (pending == null && player.media != null) player.rate = rate
    }

    override fun volume(gain: Float) {
        player.volume = (gain * 100).toInt().coerceIn(0, 100)
    }

    private fun silent() {
        if (wake.isHeld) wake.release()
        app.onPlaying(false)
    }

    // ---------- Convivência com o resto do aparelho ----------

    private val wake = context.getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "prelude:musica").apply { setReferenceCounted(false) }

    private val audio = context.getSystemService(AudioManager::class.java)
    private var hasFocus = false
    private var resumeLater = false

    private val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(
            AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build(),
        )
        .setOnAudioFocusChangeListener({ change ->
            when (change) {
                AudioManager.AUDIOFOCUS_GAIN -> { hasFocus = true; if (resumeLater) app.resume() }
                AudioManager.AUDIOFOCUS_LOSS -> { hasFocus = false; app.pause() }
                // Ligação ou voz do GPS: pausa e volta sozinho.
                AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> if (app.wantsPlay) { app.pause(); resumeLater = true }
            }
        }, Handler(Looper.getMainLooper()))
        .build()

    private fun focus(): Boolean {
        if (!hasFocus) hasFocus = audio.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        return hasFocus
    }

    init {
        // Fone desconectado: pausa em vez de tocar no alto-falante.
        val unplugged = object : BroadcastReceiver() {
            override fun onReceive(c: Context, i: Intent) { if (app.wantsPlay) app.pause() }
        }
        ContextCompat.registerReceiver(
            context, unplugged, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), ContextCompat.RECEIVER_NOT_EXPORTED,
        )
    }
}
