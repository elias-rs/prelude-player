package app.auralis.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import app.auralis.AppState
import uniffi.auralis_ffi.Song

private const val NAME_MAX = 60

/** Cópia de trabalho de uma playlist. [id] nulo = playlist nova. */
@Stable
class Draft(val id: Long?, name: String, songs: List<Song>, coverSong: Long?, photo: String?) {
    var name by mutableStateOf(name)
    val songs = mutableStateListOf<Song>().also { it.addAll(songs) }
    /** Capa de uma das músicas; sem ela e sem foto, o mosaico automático. */
    var coverSong by mutableStateOf(coverSong)
    var photo by mutableStateOf(photo)
    /** Mostra a biblioteca para escolher músicas. */
    var adding by mutableStateOf(false)
    var filter by mutableStateOf("")

    fun move(from: Int, to: Int) {
        if (from != to && from in songs.indices && to in songs.indices) songs.add(to, songs.removeAt(from))
    }

    fun toggle(song: Song) {
        if (!songs.removeAll { it.id == song.id }) songs.add(song)
    }
}

@Composable
fun EditorScreen(app: AppState, nav: Nav, draft: Draft, room: Room) {
    Column(Modifier.fillMaxSize().padding(top = room.top)) {
        if (draft.adding) AddSongs(app, draft, room) else Edit(app, nav, draft, room)
    }
}

@Composable
private fun TopBar(left: String, onLeft: () -> Unit, title: String, side: androidx.compose.ui.unit.Dp, right: @Composable () -> Unit) {
    Box(Modifier.fillMaxWidth().padding(horizontal = side).height(56.dp), Alignment.Center) {
        ActionButton(left, onLeft, Modifier.align(Alignment.CenterStart), soft = true)
        Label(title, size = 16.sp, weight = FontWeight.Bold)
        Box(Modifier.align(Alignment.CenterEnd)) { right() }
    }
}

@Composable
private fun Edit(app: AppState, nav: Nav, draft: Draft, room: Room) {
    val theme = LocalTheme.current
    TopBar("Cancelar", { nav.draft = null }, if (draft.id == null) "Nova playlist" else "Editar playlist", room.side) {
        ActionButton("Salvar", {
            val open = draft.id == null
            app.savePlaylist(draft.id, draft.name, draft.songs.map { it.id }, draft.coverSong, draft.photo) { if (open) nav.open(it) }
            nav.draft = null
        })
    }
    val list = rememberLazyListState()
    val reorder = remember(draft) { Reorder(list, draft) }
    reorder.AutoScroll()
    LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(room.side, 8.dp, room.side, room.bottom)) {
        item(key = "nome") {
            Column(Modifier.fillMaxWidth().background(theme.card, RoundedCornerShape(18.dp)).border(1.dp, theme.border, RoundedCornerShape(18.dp)).padding(16.dp, 9.dp)) {
                Label("Nome", size = 12.5.sp, color = theme.text2)
                BasicTextField(
                    draft.name, { draft.name = it.take(NAME_MAX) }, Modifier.fillMaxWidth().padding(vertical = 4.dp).semantics { contentDescription = "Nome da playlist" },
                    textStyle = TextStyle(color = theme.text, fontSize = 20.sp, fontWeight = FontWeight.Bold), cursorBrush = SolidColor(theme.accent), singleLine = true,
                )
            }
        }
        item(key = "capas") { CoverChoice(app, draft) }
        item(key = "mais") {
            Heading("Músicas")
            Row(Modifier.fillMaxWidth().height(60.dp).press(null) { draft.adding = true }.padding(start = 6.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Box(Modifier.size(48.dp).background(theme.selected, CircleShape), Alignment.Center) { Glyph(Icons.Plus, 20.dp, theme.text) }
                Label("Adicionar músicas", size = 15.sp, weight = FontWeight.SemiBold)
            }
        }
        itemsIndexed(draft.songs, key = { _, s -> s.id }) { i, song ->
            val held = reorder.held == song.id
            Row(
                Modifier.zIndex(if (held) 1f else 0f).then(if (held) Modifier else Modifier.animateItem())
                    .graphicsLayer { translationY = if (held) reorder.shift else 0f; shadowElevation = if (held) 14.dp.toPx() else 0f; shape = RoundedCornerShape(16.dp) }
                    .fillMaxWidth().height(60.dp).background(if (held) theme.dialog else Color.Transparent, RoundedCornerShape(16.dp)),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(Icons.Close, "Tirar ${song.title}", { draft.songs.remove(song); if (draft.coverSong == song.id) draft.coverSong = null }, iconSize = 17.dp)
                Cover(song.cover, 44.dp, 11.dp, Modifier.size(44.dp))
                Column(Modifier.weight(1f).padding(horizontal = 12.dp), Arrangement.spacedBy(1.dp)) {
                    Label(song.title, size = 15.sp, weight = FontWeight.SemiBold)
                    Label(song.artist, size = 13.sp, color = theme.text2)
                }
                Box(
                    Modifier.size(48.dp).semantics {
                        contentDescription = "Mover ${song.title}. Posição ${i + 1}"
                        customActions = listOf(
                            CustomAccessibilityAction("Mover para cima") { draft.move(i, i - 1); true },
                            CustomAccessibilityAction("Mover para baixo") { draft.move(i, i + 1); true },
                        )
                    }.pointerInput(song.id) {
                        detectDragGestures(
                            onDragStart = { reorder.start(song.id) }, onDragEnd = reorder::stop, onDragCancel = reorder::stop,
                        ) { change, by -> change.consume(); reorder.drag(by.y) }
                    },
                    Alignment.Center,
                ) { Glyph(Icons.Grip, 20.dp) }
            }
        }
        if (draft.id != null) item(key = "apaga") {
            val red = if (theme.dark) Color(0xFFFFB4AB) else Color(0xFFB3261E)
            Row(
                Modifier.padding(top = 20.dp).fillMaxWidth().height(64.dp).press(null) {
                    app.playlists.firstOrNull { it.id == draft.id }?.let(app::deletePlaylist)
                    nav.draft = null
                    nav.detail = null
                }.padding(start = 6.dp),
                Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
            ) {
                Box(Modifier.size(48.dp).background(theme.selected, CircleShape), Alignment.Center) { Glyph(Icons.Trash, 20.dp, red) }
                Column {
                    Label("Apagar playlist", size = 15.sp, weight = FontWeight.SemiBold, color = red)
                    Label("As músicas continuam na biblioteca", size = 13.sp, color = theme.text2)
                }
            }
        }
    }
}

@Composable
fun Heading(text: String) = Label(text, Modifier.padding(6.dp, 18.dp, 6.dp, 8.dp), size = 17.sp, weight = FontWeight.Bold)

@Composable
private fun CoverChoice(app: AppState, draft: Draft) {
    val theme = LocalTheme.current
    val pick = LocalPlatform.current.photoPicker { draft.photo = it; draft.coverSong = null }
    val covers by remember(draft) { derivedStateOf { draft.songs.filter { it.cover != null }.distinctBy { it.album }.take(12) } }
    @Composable
    fun Choice(on: Boolean, label: String, name: String?, onClick: () -> Unit, picture: @Composable () -> Unit) {
        Column(
            Modifier.width(82.dp).press(label, onClick = onClick).semantics { stateDescription = if (on) "Escolhida" else "" },
            Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally,
        ) {
            Box(Modifier.size(82.dp).border(2.dp, if (on) theme.text else Color.Transparent, RoundedCornerShape(18.dp)).padding(4.dp), Alignment.Center) { picture() }
            if (name != null) Label(name, size = 12.5.sp, color = theme.text2, align = TextAlign.Center)
        }
    }
    Heading("Capa")
    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            Choice(draft.photo == null && draft.coverSong == null, "Capa automática", "Automática", { draft.photo = null; draft.coverSong = null }) {
                Mosaic(covers.take(4).mapNotNull { it.cover }, 74.dp, 14.dp, Modifier.size(74.dp))
            }
        }
        items(covers, key = { it.id }) { song ->
            Choice(draft.photo == null && draft.coverSong == song.id, "Capa de ${song.album}", null, { draft.photo = null; draft.coverSong = song.id }) {
                Cover(song.cover, 74.dp, 14.dp, Modifier.size(74.dp))
            }
        }
        item {
            Choice(draft.photo != null, "Escolher uma foto", "Foto", pick) {
                val photo = draft.photo
                if (photo != null) Cover(photo, 74.dp, 14.dp, Modifier.size(74.dp))
                else Box(Modifier.size(74.dp).background(theme.selected, RoundedCornerShape(14.dp)), Alignment.Center) { Glyph(Icons.Plus, 22.dp) }
            }
        }
    }
}

@Composable
private fun AddSongs(app: AppState, draft: Draft, room: Room) {
    val theme = LocalTheme.current
    TopBar("Voltar", { draft.adding = false }, "Adicionar músicas", room.side) {
        Label("${draft.songs.size} na playlist", size = 12.5.sp, color = theme.text2)
    }
    Field(draft.filter, { draft.filter = it }, "Filtrar", Icons.Search, Modifier.padding(horizontal = room.side)) {}
    Spacer(Modifier.height(8.dp))
    var hits by remember { mutableStateOf(app.songs) }
    LaunchedEffect(draft.filter, app.songs) { hits = if (draft.filter.isBlank()) app.songs else app.search(draft.filter) }
    if (hits.isEmpty()) {
        Empty(Icons.Search, "Nada encontrado", "Tente outra parte do nome.", null) {}
        return
    }
    val inside by remember(draft) { derivedStateOf { draft.songs.mapTo(HashSet()) { it.id } } }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(room.side, 0.dp, room.side, room.bottom)) {
        items(hits, key = { it.id }) { song ->
            val on = song.id in inside
            Row(
                Modifier.fillMaxWidth().height(60.dp).press(null) { draft.toggle(song) }
                    .semantics { stateDescription = if (on) "Na playlist" else "Fora da playlist" }.padding(horizontal = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Cover(song.cover, 48.dp, 11.dp, Modifier.size(48.dp))
                Column(Modifier.weight(1f).padding(horizontal = 12.dp), Arrangement.spacedBy(1.dp)) {
                    Label(song.title, size = 15.sp, weight = FontWeight.SemiBold)
                    Label(song.artist, size = 13.sp, color = theme.text2)
                }
                Box(Modifier.size(30.dp).background(if (on) theme.play else Color.Transparent, CircleShape), Alignment.Center) {
                    Glyph(if (on) Icons.Check else Icons.Plus, 17.dp, if (on) theme.onPlay else theme.text2)
                }
            }
        }
    }
}

/** Troca a ordem enquanto o dedo segura a alça; perto das bordas a lista rola sozinha. */
@Stable
private class Reorder(private val list: LazyListState, private val draft: Draft) {
    var held by mutableStateOf<Long?>(null)
        private set
    var shift by mutableFloatStateOf(0f)
        private set

    fun start(id: Long) { held = id; shift = 0f }
    fun stop() { held = null; shift = 0f }
    fun drag(by: Float) { shift += by; settle() }

    private fun settle() {
        val id = held ?: return
        val shown = list.layoutInfo.visibleItemsInfo
        val me = shown.firstOrNull { it.key == id } ?: return
        val from = draft.songs.indexOfFirst { it.id == id }
        val head = shown.firstOrNull { row -> draft.songs.any { it.id == row.key } } ?: return
        // A lista ainda não se redesenhou depois da última troca: espera.
        if (draft.songs.getOrNull(from + head.index - me.index)?.id != head.key) return
        val middle = me.offset + shift + me.size / 2f
        val over = shown.firstOrNull { it.key != id && middle >= it.offset && middle < it.offset + it.size } ?: return
        val to = draft.songs.indexOfFirst { it.id == over.key }
        if (to < 0) return
        val top = list.firstVisibleItemIndex
        val keep = list.firstVisibleItemScrollOffset
        shift += me.offset - over.offset
        draft.move(from, to)
        // Sem isto a lista seguiria o item que estava no alto.
        if (me.index == top || over.index == top) list.requestScrollToItem(top, keep)
    }

    @Composable
    fun AutoScroll() {
        LaunchedEffect(held) {
            val id = held ?: return@LaunchedEffect
            while (true) {
                withFrameNanos { }
                val info = list.layoutInfo
                val me = info.visibleItemsInfo.firstOrNull { it.key == id } ?: continue
                val y = me.offset + shift
                val edge = me.size * 0.8f
                val end = info.viewportEndOffset - info.afterContentPadding
                val speed = when {
                    y < info.viewportStartOffset + edge && shift < 0 -> -0.16f * me.size
                    y + me.size > end - edge && shift > 0 -> 0.16f * me.size
                    else -> continue
                }
                shift += list.scrollBy(speed)
                settle()
            }
        }
    }
}
