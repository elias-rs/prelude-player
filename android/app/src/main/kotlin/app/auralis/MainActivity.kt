package app.auralis

import android.Manifest
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.painterResource
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import app.auralis.ui.AuralisUi
import app.auralis.ui.Permission
import com.google.common.util.concurrent.ListenableFuture

class MainActivity : ComponentActivity() {
    private val auralis get() = application as AuralisApp
    private val audio = if (Build.VERSION.SDK_INT >= 33) Manifest.permission.READ_MEDIA_AUDIO else Manifest.permission.READ_EXTERNAL_STORAGE
    private var refused = false
    private var granted by mutableStateOf(false)
    private var controller: ListenableFuture<MediaController>? = null

    private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) {
            check()
        } else if (shouldShowRequestPermissionRationale(audio) || !refused) {
            // Fechar a pergunta sem responder também cai aqui: não mudar de tela por isso.
            refused = true
            auralis.state.say("Sem essa permissão, não consigo mostrar suas músicas")
        } else {
            // Negado de vez: o Android não pergunta mais, só os ajustes resolvem.
            startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val app = auralis.state
        val nav = auralis.nav
        if (savedInstanceState == null) openPlayer(intent)
        setContent {
            val dark = if (app.prefs.autoTheme) isSystemInDarkTheme() else app.prefs.dark
            LaunchedEffect(dark) {
                val style = if (dark) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                enableEdgeToEdge(style, style)
            }
            BackHandler(nav.canBack) { nav.back() }
            AuralisUi(app, nav, auralis.covers, auralis.platform, Permission(granted) { ask.launch(audio) }, ABOUT, painterResource(R.drawable.prelude))
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        openPlayer(intent)
    }

    /** Vindo da capa do widget: direto para a tela Tocando. */
    private fun openPlayer(intent: Intent) {
        if (intent.action == PLAYER) auralis.nav.player = true
    }

    override fun onStart() {
        super.onStart()
        check()
        // Ligado à sessão, o serviço existe antes do primeiro "tocar".
        controller = MediaController.Builder(this, SessionToken(this, ComponentName(this, PlaybackService::class.java))).buildAsync()
    }

    override fun onStop() {
        auralis.state.save()
        controller?.let(MediaController::releaseFuture)
        controller = null
        super.onStop()
    }

    private fun check() {
        granted = checkSelfPermission(audio) == PackageManager.PERMISSION_GRANTED
        if (granted) auralis.watchLibrary()
    }

    companion object {
        const val PLAYER = "app.preludeplayer.TOCANDO"

        private val ABOUT = """
            Prelude Player ${BuildConfig.VERSION_NAME}
            Núcleo em Rust e interface em Jetpack Compose.
            Áudio e codecs: libVLC, do projeto VideoLAN (LGPL 2.1 ou posterior). O Prelude Player não é um produto da VideoLAN.
            Suas músicas e listas ficam só neste aparelho. O app não usa a internet.
        """.trimIndent()
    }
}
