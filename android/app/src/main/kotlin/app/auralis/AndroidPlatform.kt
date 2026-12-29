package app.auralis

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Build
import android.os.PowerManager
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import app.auralis.ui.Fold
import app.auralis.ui.PixelImage
import app.auralis.ui.Platform
import java.nio.ByteBuffer
import kotlinx.coroutines.launch

class AndroidPlatform(private val context: Context, private val covers: MediaCovers) : Platform {
    private val power = context.getSystemService(PowerManager::class.java)

    override val blurs = Build.VERSION.SDK_INT >= 31

    @Composable
    override fun saving(): Boolean {
        var on by remember { mutableStateOf(power.isPowerSaveMode) }
        DisposableEffect(Unit) {
            val receiver = object : BroadcastReceiver() {
                override fun onReceive(c: Context, i: Intent) { on = power.isPowerSaveMode }
            }
            context.registerReceiver(receiver, IntentFilter(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED))
            onDispose { context.unregisterReceiver(receiver) }
        }
        return on
    }

    override fun canvas(width: Int, height: Int): PixelImage {
        // Duas, alternadas: enquanto uma está na tela, a outra recebe o próximo quadro.
        val pair = List(2) { Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888) }
        val images = pair.map { it.asImageBitmap() }
        var at = 0
        return PixelImage { rgba ->
            at = 1 - at
            pair[at].copyPixelsFromBuffer(ByteBuffer.wrap(rgba))
            images[at]
        }
    }

    /**
     * A dobra, só enquanto o aparelho está meio aberto e o app ocupa a tela toda.
     * O sensor dá o ângulo; o lado da dobra vem do formato: em aparelhos que
     * abrem como livro ela é vertical na posição natural, nos que fecham como
     * concha é horizontal. Girar a tela inverte.
     */
    @Composable
    override fun fold(): Fold? {
        val config = LocalConfiguration.current
        val activity = LocalActivity.current
        var half by remember { mutableStateOf(false) }
        DisposableEffect(Unit) {
            val sensors = context.getSystemService(SensorManager::class.java)
            val hinge = if (Build.VERSION.SDK_INT >= 30) sensors.getDefaultSensor(Sensor.TYPE_HINGE_ANGLE) else null
            val listener = object : SensorEventListener {
                override fun onSensorChanged(event: SensorEvent) { half = event.values[0] in 40f..145f }
                override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) = Unit
            }
            if (hinge != null) sensors.registerListener(listener, hinge, SensorManager.SENSOR_DELAY_NORMAL)
            onDispose { sensors.unregisterListener(listener) }
        }
        if (!half || activity == null || activity.isInMultiWindowMode) return null
        @Suppress("DEPRECATION") // o substituto só existe a partir do Android 11
        val turned = activity.windowManager.defaultDisplay.rotation % 2 == 1
        val book = config.smallestScreenWidthDp >= 560
        return Fold(vertical = book != turned)
    }

    @Composable
    override fun photoPicker(onPicked: (String) -> Unit): () -> Unit {
        val scope = rememberCoroutineScope()
        val pick = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
            if (uri != null) scope.launch { covers.keepPhoto(uri)?.let(onPicked) }
        }
        return { pick.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }
    }

    override fun keepGestures(modifier: Modifier) = modifier.systemGestureExclusion()
}
