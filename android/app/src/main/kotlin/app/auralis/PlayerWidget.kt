package app.auralis

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Shader
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.util.SizeF
import android.widget.RemoteViews
import android.widget.RemoteViewsService
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.vector.PathParser
import androidx.core.graphics.ColorUtils
import java.io.ByteArrayOutputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.auralis_ffi.Song
import uniffi.auralis_ffi.formatTime
import uniffi.auralis_ffi.waveStill

/** Recebe os toques do widget e os avisos de tamanho do Android. */
class PlayerWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = wake(context) { it.widget.push() }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
        wake(context) { it.widget.push() }

    override fun onReceive(context: Context, intent: Intent) {
        val act = intent.action.orEmpty()
        if (!act.startsWith(ACT)) return super.onReceive(context, intent)
        wake(context) { app ->
            val state = app.state
            when (act.removePrefix(ACT)) {
                "tocar" -> state.toggle()
                "proxima" -> state.next()
                "anterior" -> state.prev()
                "aleatorio" -> state.toggleShuffle()
                "favorita" -> state.current?.let(state::toggleFavorite)
                "pular" -> state.jump(intent.getIntExtra(ROW, 0))
            }
        }
    }

    /** Com o app fechado, espera a biblioteca voltar de onde parou e só então age. */
    private fun wake(context: Context, act: (AuralisApp) -> Unit) {
        val app = context.applicationContext as AuralisApp
        val pending = goAsync()
        app.scope.launch {
            try {
                if (app.wake()) act(app) else app.widget.push()
            } finally {
                pending.finish()
            }
        }
    }

    companion object {
        const val ACT = "app.preludeplayer.widget."
        const val ROW = "linha"
        const val MAX_ROWS = 50
    }
}

/** As próximas da fila, no tamanho 4 x 4. */
class WidgetQueue : RemoteViewsService() {
    override fun onGetViewFactory(intent: Intent): RemoteViewsFactory = Rows(application as AuralisApp)

    /** As funções abaixo rodam fora da thread da interface: leem uma cópia pronta. */
    private class Rows(private val app: AuralisApp) : RemoteViewsFactory {
        private var rows: List<Pair<Int, Song>> = emptyList()

        override fun onCreate() = Unit
        override fun onDestroy() = Unit
        override fun onDataSetChanged() { rows = app.widget.next }
        override fun getCount() = rows.size
        override fun getLoadingView(): RemoteViews? = null
        override fun getViewTypeCount() = 1
        override fun getItemId(position: Int) = rows.getOrNull(position)?.first?.toLong() ?: 0L
        override fun hasStableIds() = true

        override fun getViewAt(position: Int): RemoteViews =
            rows.getOrNull(position)?.let { (slot, song) -> row(app, slot, song) } ?: RemoteViews(app.packageName, R.layout.widget_linha)
    }

    companion object {
        /** Uma música da fila. Chamar fora da thread da interface. */
        fun row(app: AuralisApp, slot: Int, song: Song): RemoteViews {
            val v = RemoteViews(app.packageName, R.layout.widget_linha)
            v.setTextViewText(R.id.titulo, song.title)
            v.setTextViewText(R.id.artista, song.artist)
            v.setTextViewText(R.id.duracao, formatTime(song.durationMs))
            val dp = app.resources.displayMetrics.density
            app.covers.still(song.cover, (38 * dp).toInt(), 11 * dp)?.let { v.setImageViewIcon(R.id.capa, packed(it)) }
            v.setOnClickFillInIntent(R.id.linha, Intent().putExtra(PlayerWidget.ROW, slot))
            return v
        }

        /** Vai como arquivo dentro da linha: soltas, o Android troca as capas de lugar. */
        private fun packed(cover: Bitmap): Icon {
            val out = ByteArrayOutputStream()
            @Suppress("DEPRECATION") // o nome novo só existe a partir do Android 11
            cover.compress(Bitmap.CompressFormat.WEBP, 88, out)
            return Icon.createWithData(out.toByteArray(), 0, out.size())
        }
    }
}

/** Desenha o widget. Nada aqui acorda o aparelho: com a tela apagada, não há o que atualizar. */
class WidgetPainter(private val app: AuralisApp, private val scope: CoroutineScope) {
    private val manager = AppWidgetManager.getInstance(app)
    private val name = ComponentName(app, PlayerWidget::class.java)
    private var last: Any? = null
    private var job: Job? = null
    private var ticker: Job? = null

    /** Posição na fila e música, para a lista do tamanho maior. */
    @Volatile var next: List<Pair<Int, Song>> = emptyList(); private set

    /** Chamado a cada mudança no player; só redesenha se algo do widget mudou. */
    fun changed() {
        val s = app.state
        val key = listOf(s.current?.id, s.current?.favorite, s.wantsPlay, s.queue, s.colors)
        if (key == last) return
        last = key
        if (manager.getAppWidgetIds(name).isEmpty()) return
        push()
    }

    fun push() {
        job?.cancel()
        job = scope.launch {
            delay(120) // junta mudanças seguidas
            draw(list = true)
        }
        ticker?.cancel()
        if (!app.state.wantsPlay) return
        ticker = scope.launch {
            val power = app.getSystemService(PowerManager::class.java)
            while (true) {
                delay(60_000)
                if (manager.getAppWidgetIds(name).isEmpty()) break
                if (power.isInteractive) draw(list = false)
            }
        }
    }

    private suspend fun draw(list: Boolean) {
        val ids = manager.getAppWidgetIds(name)
        if (ids.isEmpty()) return
        val s = app.state
        val song = s.current
        val colors = s.colors
        val playing = s.wantsPlay
        val shuffle = s.queue.shuffle
        val part = if (s.duration > 0) s.position.toFloat() / s.duration else 0f
        if (list) {
            val from = s.queue.position + 1
            val rows = s.queue.songs.drop(from).take(PlayerWidget.MAX_ROWS)
            next = s.songsOf(rows).let { found -> if (found.size == rows.size) found.mapIndexed { i, it -> from + i to it } else emptyList() }
        }
        withContext(Dispatchers.Default) {
            val dp = app.resources.displayMetrics.density
            val small = app.covers.still(song?.cover, (60 * dp).toInt(), 18 * dp)
            val large = app.covers.still(song?.cover, (146 * dp).toInt(), 20 * dp)
            fun views(layout: Int): RemoteViews {
                val v = RemoteViews(app.packageName, layout)
                val strip = layout == R.layout.widget_faixa
                v.setTextViewText(R.id.titulo, song?.title ?: "Prelude")
                v.setTextViewText(R.id.artista, song?.artist ?: "Escolha uma música")
                val cover = if (strip) small else large
                if (cover != null) v.setImageViewBitmap(R.id.capa, cover) else v.setImageViewResource(R.id.capa, R.drawable.prelude)
                v.setImageViewBitmap(R.id.onda, wave(if (strip) 130 else 210, if (strip) 18 else 30, dp, part, playing, colors.main.toInt(), colors.tones.map { it.toInt() }))
                v.setImageViewResource(R.id.play, if (playing) R.drawable.w_pause else R.drawable.w_play)
                v.setContentDescription(R.id.tocar, if (playing) "Pausar" else "Tocar")
                // 13% da cor da capa sobre o fundo do tema, claro ou escuro.
                val light = ColorUtils.blendARGB(0xFFFDFDFE.toInt(), colors.main.toInt(), 0.13f)
                val dark = ColorUtils.blendARGB(0xFF1F2126.toInt(), colors.main.toInt(), 0.13f)
                tint(v, R.id.fundo, light, dark)
                val open = PendingIntent.getActivity(app, 1, Intent(app, MainActivity::class.java).setAction(MainActivity.PLAYER), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
                v.setOnClickPendingIntent(R.id.capa, open)
                if (song == null) v.setOnClickPendingIntent(R.id.fundo, open)
                v.setOnClickPendingIntent(R.id.tocar, if (song == null) open else act("tocar"))
                v.setOnClickPendingIntent(R.id.anterior, act("anterior"))
                v.setOnClickPendingIntent(R.id.proxima, act("proxima"))
                if (!strip) {
                    val on = song?.favorite == true
                    v.setImageViewResource(R.id.favorita, if (on) R.drawable.w_heart_fill else R.drawable.w_heart)
                    v.setContentDescription(R.id.favorita, if (on) "Tirar das favoritas" else "Favoritar")
                    if (on) tint(v, R.id.favorita, colors.textLight.toInt(), colors.textDark.toInt()) else tint(v, R.id.favorita, INK, PAPER)
                    v.setOnClickPendingIntent(R.id.favorita, act("favorita"))
                    v.setInt(R.id.aleatorio, "setImageAlpha", if (shuffle) 255 else 120)
                    v.setContentDescription(R.id.aleatorio, if (shuffle) "Ordem aleatória ligada" else "Ordem aleatória desligada")
                    v.setOnClickPendingIntent(R.id.aleatorio, act("aleatorio"))
                }
                if (layout == R.layout.widget_grande) {
                    if (Build.VERSION.SDK_INT >= 31) {
                        val items = RemoteViews.RemoteCollectionItems.Builder().setHasStableIds(true).setViewTypeCount(1)
                        for ((slot, track) in next) items.addItem(slot.toLong(), WidgetQueue.row(app, slot, track))
                        v.setRemoteAdapter(R.id.fila, items.build())
                    } else {
                        @Suppress("DEPRECATION")
                        v.setRemoteAdapter(R.id.fila, Intent(app, WidgetQueue::class.java))
                    }
                    v.setPendingIntentTemplate(R.id.fila, act("pular", PendingIntent.FLAG_MUTABLE))
                }
                return v
            }
            if (Build.VERSION.SDK_INT >= 31) {
                val sizes = mapOf(
                    SizeF(180f, 40f) to views(R.layout.widget_faixa),
                    SizeF(250f, 156f) to views(R.layout.widget_medio),
                    SizeF(250f, 270f) to views(R.layout.widget_grande),
                )
                manager.updateAppWidget(ids, RemoteViews(sizes))
            } else {
                for (id in ids) {
                    // Em pé, a altura disponível é a máxima informada.
                    val high = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT)
                    manager.updateAppWidget(id, views(if (high >= 270) R.layout.widget_grande else if (high >= 156) R.layout.widget_medio else R.layout.widget_faixa))
                }
            }
        }
        @Suppress("DEPRECATION")
        if (list && Build.VERSION.SDK_INT < 31) manager.notifyAppWidgetViewDataChanged(ids, R.id.fila)
    }

    /** No Android 12 em diante o próprio widget troca ao mudar o tema. */
    private fun tint(v: RemoteViews, id: Int, light: Int, dark: Int) {
        if (Build.VERSION.SDK_INT >= 31) {
            v.setColorInt(id, "setColorFilter", light, dark)
        } else {
            val night = app.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
            v.setInt(id, "setColorFilter", if (night) dark else light)
        }
    }

    private fun act(name: String, flag: Int = PendingIntent.FLAG_IMMUTABLE): PendingIntent {
        val intent = Intent(app, PlayerWidget::class.java).setAction(PlayerWidget.ACT + name)
        // Antes do Android 12 não existia a marca "mutável": era o normal.
        val how = if (flag == PendingIntent.FLAG_MUTABLE && Build.VERSION.SDK_INT < 31) 0 else flag
        return PendingIntent.getBroadcast(app, 0, intent, how or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    /** As ondas do player minimizado, paradas. */
    private fun wave(w: Int, h: Int, dp: Float, part: Float, playing: Boolean, main: Int, tones: List<Int>): Bitmap {
        val bitmap = Bitmap.createBitmap((w * dp).toInt(), (h * dp).toInt(), Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.scale(dp, dp)
        val pen = Paint(Paint.ANTI_ALIAS_FLAG)
        val y = h * 0.76f
        pen.color = RAIL
        canvas.drawRoundRect(w * part + 6f, y - 1.5f, w.toFloat(), y + 1.5f, 1.5f, 1.5f, pen)
        waveStill(w.toFloat(), h.toFloat(), part, 9f, playing).forEachIndexed { i, path ->
            pen.color = if (i < 4) ColorUtils.setAlphaComponent(tones[3 - i], if (i == 0) 128 else 158) else main
            canvas.drawPath(PathParser().parsePathString(path).toPath().asAndroidPath(), pen)
        }
        return bitmap
    }

    private companion object {
        const val INK = 0xFF14161B.toInt()
        const val PAPER = 0xFFF3F4F6.toInt()
        /** Cinza que aparece no claro e no escuro. */
        const val RAIL = 0x59808898
    }
}

/** Cantos redondos já na imagem: o widget não sabe recortar em todas as versões. */
fun rounded(from: Bitmap, px: Int, radius: Float): Bitmap {
    val out = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888)
    val side = minOf(from.width, from.height)
    val k = px / side.toFloat()
    val at = Matrix().apply {
        setTranslate(-(from.width - side) / 2f, -(from.height - side) / 2f)
        postScale(k, k)
    }
    val pen = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    pen.shader = BitmapShader(from, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply { setLocalMatrix(at) }
    Canvas(out).drawRoundRect(0f, 0f, px.toFloat(), px.toFloat(), radius, radius, pen)
    return out
}
