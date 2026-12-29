package app.auralis

import android.Manifest
import android.app.Application
import android.content.ComponentName
import android.content.pm.PackageManager
import android.database.ContentObserver
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import app.auralis.ui.Nav
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import uniffi.auralis_ffi.Auralis

/** Dono de tudo que precisa sobreviver às telas: núcleo, motor e estado. */
class AuralisApp : Application() {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    @OptIn(ExperimentalCoroutinesApi::class)
    private val disk = Dispatchers.IO.limitedParallelism(1)

    val covers by lazy { MediaCovers(this) }
    val platform by lazy { AndroidPlatform(this, covers) }
    val nav = Nav()
    val widget by lazy { WidgetPainter(this, scope) }

    val state: AppState by lazy {
        val engine = VlcEngine(this)
        AppState(Auralis(filesDir.path), engine, MediaSource(this, covers), AndroidWeb(covers), scope, disk).also {
            engine.attach(it)
            it.listen { widget.changed() }
        }
    }

    private val main = Handler(Looper.getMainLooper())
    private val rescan = Runnable { state.refresh() }
    private var observer: ContentObserver? = null

    /**
     * Prepara o app para um pedido vindo do widget: a última fila no mesmo ponto
     * e o serviço de som ligado. `false` se não há permissão ou demorou demais.
     */
    suspend fun wake(): Boolean {
        val audio = if (Build.VERSION.SDK_INT >= 33) Manifest.permission.READ_MEDIA_AUDIO else Manifest.permission.READ_EXTERNAL_STORAGE
        if (checkSelfPermission(audio) != PackageManager.PERMISSION_GRANTED) return false
        watchLibrary()
        withTimeoutOrNull(7_000) { while (!state.ready) delay(40) } ?: return false
        // Ligado à sessão, o serviço passa para o primeiro plano assim que tocar.
        val link = MediaController.Builder(this, SessionToken(this, ComponentName(this, PlaybackService::class.java))).buildAsync()
        withTimeoutOrNull(2_000) { while (!link.isDone) delay(20) }
        main.postDelayed({ MediaController.releaseFuture(link) }, 5_000)
        return true
    }

    /** Primeira leitura e, dali em diante, sempre que o Android notar músicas novas. */
    fun watchLibrary() {
        if (observer != null) return
        observer = object : ContentObserver(main) {
            override fun onChange(selfChange: Boolean) {
                // Copiar um álbum gera dezenas de avisos: espera assentar.
                main.removeCallbacks(rescan)
                main.postDelayed(rescan, 2_000)
            }
        }.also { contentResolver.registerContentObserver(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, true, it) }
        state.refresh()
    }
}
