package app.auralis

import android.app.PendingIntent
import android.content.Intent
import android.os.Looper
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import uniffi.auralis_ffi.Song

/** Mantém a música tocando com a tela apagada e cuida da notificação de mídia. */
@OptIn(UnstableApi::class)
class PlaybackService : MediaSessionService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private lateinit var app: AppState
    private var session: MediaSession? = null
    private var artJob: Job? = null
    private var unlisten: () -> Unit = {}

    override fun onCreate() {
        super.onCreate()
        val notification = DefaultMediaNotificationProvider.Builder(this).setChannelName(R.string.tocando_agora).build()
        notification.setSmallIcon(R.drawable.ic_stat_prelude)
        setMediaNotificationProvider(notification)
        val auralis = application as AuralisApp
        app = auralis.state
        val player = SessionPlayer(app)
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        session = MediaSession.Builder(this, player).setSessionActivity(open).build()
        var shown: Long? = null
        unlisten = app.listen {
            val song = app.current
            if (song?.id != shown) {
                shown = song?.id
                player.art = null
                artJob?.cancel()
                artJob = scope.launch {
                    player.art = auralis.covers.artwork(song?.cover)
                    player.refresh()
                }
            }
            player.refresh()
        }
        app.onPlayback()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    /** App tirado dos recentes: se está tocando continua, senão encerra. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        app.save()
        if (!app.wantsPlay) stopSelf()
    }

    override fun onDestroy() {
        unlisten()
        if (app.wantsPlay) app.pause()
        scope.cancel()
        session?.run { player.release(); release() }
        session = null
        super.onDestroy()
    }
}

/** Mostra o estado do Prelude na língua do Media3. Quem decide continua sendo o AppState. */
@OptIn(UnstableApi::class)
private class SessionPlayer(private val app: AppState) : SimpleBasePlayer(Looper.getMainLooper()) {
    var art: ByteArray? = null

    fun refresh() = invalidateState()

    override fun getState(): State {
        val base = State.Builder().setAvailableCommands(COMMANDS)
        val current = app.current ?: return base.setPlaybackState(Player.STATE_IDLE).build()
        val at = app.queue.position
        val around = app.around().takeIf { it.size == 3 && it[1].id == current.id }
        val items = around?.mapIndexed { i, s -> item(s, at - 1 + i, i == 1) } ?: listOf(item(current, at, true))
        val position = if (app.playing) PositionSupplier.getExtrapolating(app.position, app.prefs.rate) else PositionSupplier.getConstant(app.position)
        return base
            .setPlaybackState(Player.STATE_READY)
            .setPlayWhenReady(app.wantsPlay, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
            .setPlaybackParameters(PlaybackParameters(app.prefs.rate))
            .setPlaylist(items)
            .setCurrentMediaItemIndex(if (around != null) 1 else 0)
            .setContentPositionMs(position)
            .build()
    }

    private fun item(song: Song, slot: Int, current: Boolean): MediaItemData {
        val info = MediaMetadata.Builder().setTitle(song.title).setArtist(song.artist).setAlbumTitle(song.album)
        if (current) art?.let { info.setArtworkData(it, MediaMetadata.PICTURE_TYPE_FRONT_COVER) }
        val ms = if (current && app.duration > 0) app.duration else song.durationMs
        // A posição entra na identidade: a mesma música pode estar duas vezes na fila.
        return MediaItemData.Builder("$slot:${song.id}")
            .setMediaItem(MediaItem.Builder().setMediaId(song.id.toString()).setMediaMetadata(info.build()).build())
            .setDurationUs(if (ms > 0) ms * 1000 else C.TIME_UNSET)
            .setIsSeekable(true)
            .build()
    }

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> {
        if (playWhenReady) app.resume() else app.pause()
        return Futures.immediateVoidFuture()
    }

    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int): ListenableFuture<*> {
        when (seekCommand) {
            Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> app.next()
            Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> app.prev()
            else -> app.seek(if (positionMs == C.TIME_UNSET) 0 else positionMs)
        }
        return Futures.immediateVoidFuture()
    }

    override fun handleStop(): ListenableFuture<*> {
        app.pause()
        return Futures.immediateVoidFuture()
    }

    override fun handleRelease(): ListenableFuture<*> = Futures.immediateVoidFuture()

    private companion object {
        val COMMANDS: Player.Commands = Player.Commands.Builder().addAll(
            Player.COMMAND_PLAY_PAUSE, Player.COMMAND_STOP, Player.COMMAND_RELEASE,
            Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
            Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
            Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM, Player.COMMAND_GET_CURRENT_MEDIA_ITEM,
            Player.COMMAND_GET_TIMELINE, Player.COMMAND_GET_METADATA,
        ).build()
    }
}
