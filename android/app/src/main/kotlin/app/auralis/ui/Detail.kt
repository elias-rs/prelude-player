package app.auralis.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.auralis.AppState
import kotlin.math.roundToInt
import uniffi.auralis_ffi.Collection
import uniffi.auralis_ffi.Kind
import uniffi.auralis_ffi.Song

/** "1 h 12 min" ou "48 min". */
fun minutes(ms: Long): String {
    val all = (ms / 60_000.0).roundToInt()
    return if (all >= 60) "${all / 60} h ${all % 60} min" else "$all min"
}

/** Álbum, artista, pasta ou playlist: a capa inteira, sem cortes, e abaixo vêm detalhes, botões e faixas. */
@Composable
fun DetailScreen(app: AppState, nav: Nav, item: Collection, room: Room) {
    val playlist = item.id != null
    // A biblioteca pode mudar com a tela aberta (música nova, playlist editada).
    val pool = when (item.kind) {
        Kind.PLAYLIST -> app.playlists
        Kind.FOLDER -> app.folders
        Kind.ARTIST -> app.artists
        Kind.ALBUM -> app.albums
    }
    val live = if (playlist) pool.firstOrNull { it.id == item.id } else pool.firstOrNull { it.name == item.name && (item.kind != Kind.ALBUM || it.artist == item.artist) } ?: item
    var songs by remember { mutableStateOf<List<Song>>(emptyList()) }
    LaunchedEffect(live, app.songs) { if (live == null) nav.detail = null else songs = app.songsOf(live.songs) }
    val ids = remember(songs) { songs.map { it.id } }
    val list = rememberLazyListState()
    val behind = rememberBehind()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // Dos lados sobra lugar para o botão de voltar.
        val side = minOf(maxWidth - 124.dp, 340.dp, maxHeight * 0.5f)
        val columns = Columns(maxWidth)
        LazyColumn(Modifier.fillMaxSize().behindGlass(behind), list, contentPadding = PaddingValues(bottom = room.bottom)) {
            item(key = "capa", contentType = 1) { FullCover((live ?: item).covers, side, room.top + 10.dp) }
            item(key = "ficha", contentType = 2) {
                Head(app, live ?: item, songs, Modifier.padding(24.dp, 18.dp, 24.dp, 16.dp), { live?.let { nav.edit(app, it) } }) { nav.addTo(live ?: item) }
            }
            if (songs.isEmpty() && playlist) {
                item(key = "vazia") {
                    Column(Modifier.fillMaxWidth().padding(24.dp, 8.dp), Arrangement.spacedBy(10.dp), Alignment.CenterHorizontally) {
                        Label("Playlist vazia", size = 17.sp, weight = FontWeight.Bold)
                        Label("Escolha as músicas que vão entrar nela.", color = LocalTheme.current.text2)
                        ActionButton("Adicionar músicas", { live?.let { nav.edit(app, it, adding = true) } }, icon = Icons.Plus)
                    }
                }
            }
            itemsIndexed(songs, key = { _, s -> s.id }, contentType = { _, _ -> 0 }) { i, song ->
                Box(Modifier.padding(horizontal = room.side)) {
                    SongRow(
                        app, song, { app.play(ids, i) }, { nav.options(song) }, columns, number = i + 1,
                        first = i == 0, last = i == songs.lastIndex,
                    )
                }
            }
        }
        // Presa no alto: volta de qualquer ponto da lista.
        Box(Modifier.padding(start = 10.dp, top = room.top + 6.dp).size(48.dp).glass(behind, CircleShape, Glass.Neutral)) {
            IconButton(Icons.Back, "Voltar", { nav.detail = null }, tint = LocalTheme.current.text)
        }
    }
}

@Composable
private fun Head(app: AppState, item: Collection, songs: List<Song>, modifier: Modifier, onEdit: () -> Unit, onKeep: () -> Unit) {
    val theme = LocalTheme.current
    val ids = remember(songs) { songs.map { it.id } }
    val time = minutes(songs.sumOf { it.durationMs })
    // Na linha do artista já está quantas músicas são.
    val size = if (item.kind == Kind.ARTIST) time else "${count(songs.size)}, $time"
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(3.dp), Alignment.CenterHorizontally) {
        val kind = when (item.kind) { Kind.PLAYLIST -> "Playlist"; Kind.FOLDER -> "Pasta"; Kind.ARTIST -> "Artista"; Kind.ALBUM -> "Álbum" }
        Label(kind, color = theme.text2)
        Label(item.name, size = 27.sp, weight = FontWeight.ExtraBold, align = TextAlign.Center, lines = 3)
        val line = when {
            item.id != null -> null
            item.kind != Kind.ALBUM -> item.path
            else -> if (item.year > 0) "${item.artist} · ${item.year}" else item.artist
        }
        if (!line.isNullOrBlank()) Label(line, color = theme.text2, align = TextAlign.Center, lines = 3)
        Label(size, color = theme.text2)
        Row(Modifier.padding(top = 10.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Round(Icons.Shuffle, "Tocar em ordem aleatória") { app.shuffleAll(ids) }
            ActionButton("Tocar", { app.playAll(ids) }, icon = Icons.Play, large = true)
            if (item.id != null) Round(Icons.Pencil, "Editar playlist", onEdit)
            else Round(Icons.Plus, "Adicionar tudo a uma playlist", onKeep)
        }
    }
}

@Composable
private fun Round(icon: androidx.compose.ui.graphics.vector.ImageVector, label: String, onClick: () -> Unit) {
    val theme = LocalTheme.current
    IconButton(icon, label, onClick, Modifier.background(theme.selected, CircleShape), tint = theme.text, iconSize = 21.dp)
}

/** A capa inteira e nítida, de bordas limpas. */
@Composable
private fun FullCover(covers: List<String>, side: Dp, top: Dp) {
    val radius = if (LocalTheme.current.look == ORIGINAL) 12.dp else 24.dp
    Box(Modifier.fillMaxWidth().padding(top = top), Alignment.TopCenter) {
        Mosaic(covers, if (covers.size > 1) side / 2 else side, radius, Modifier.size(side))
    }
}
