package app.auralis.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.auralis.AppState
import app.auralis.ORDERS
import uniffi.auralis_ffi.Collection
import uniffi.auralis_ffi.Kind
import uniffi.auralis_ffi.Song
import uniffi.auralis_ffi.formatTime

/** `lit`: a letra escolhida na lateral acende as linhas dela. */
@Composable
private fun Modifier.row(current: Boolean, lit: Boolean, first: Boolean = false, last: Boolean = false, onClick: () -> Unit): Modifier {
    val theme = LocalTheme.current
    val blocks = theme.look == EXPRESSIVE
    val rest = if (blocks) theme.block else theme.clear
    val color by animateColorAsState(if (current) theme.current.compositeOver(rest) else if (lit) theme.accent.copy(alpha = 0.10f).compositeOver(rest) else rest, tween(180))
    if (blocks) {
        // Um bloco por linha; o primeiro e o último arredondam o grupo.
        val up = if (first) 22.dp else 8.dp
        val down = if (last) 22.dp else 8.dp
        return padding(bottom = 3.dp).fillMaxWidth().height(60.dp).press(null, onClick = onClick)
            .background(color, RoundedCornerShape(up, up, down, down)).padding(start = 8.dp)
    }
    return fillMaxWidth().height(60.dp).press(null, onClick = onClick)
        .drawBehind { if (color.alpha > 0f) drawRoundRect(color, cornerRadius = CornerRadius(theme.rowRadius.toPx())) }
        .padding(start = 6.dp)
}

/** O que cabe na linha: decidido pela largura, não pelo tipo de aparelho. */
class Columns(width: Dp) {
    val time = width >= 430.dp
    val album = width >= 640.dp
}

@Composable
fun SongRow(
    app: AppState, song: Song, onClick: () -> Unit, onMenu: () -> Unit, columns: Columns,
    lit: Boolean = false,
    /** Em álbuns e playlists, o número no lugar da capa. */
    number: Int? = null,
    first: Boolean = false, last: Boolean = false,
) {
    val theme = LocalTheme.current
    val current = song.id == app.current?.id
    Row(Modifier.row(current, lit, first, last, onClick), verticalAlignment = Alignment.CenterVertically) {
        if (number == null) Cover(song.cover, 48.dp, if (theme.look == ORIGINAL) 8.dp else 11.dp, Modifier.size(48.dp))
        else Box(Modifier.size(40.dp, 48.dp), Alignment.Center) {
            if (current) Bars(app.playing) else Label("$number", color = theme.text2, align = TextAlign.Center)
        }
        Column(Modifier.weight(1f).padding(horizontal = 12.dp), Arrangement.spacedBy(1.dp)) {
            Label(song.title, size = 15.sp, weight = FontWeight.SemiBold, color = if (current) theme.accentText else theme.text)
            Label(song.artist, size = 13.sp, color = theme.text2)
        }
        if (columns.album) Label(song.album, Modifier.weight(0.62f).padding(end = 12.dp), color = theme.text2)
        if (columns.album) Box(Modifier.width(22.dp)) { if (song.favorite) Glyph(Icons.HeartFill, 16.dp, theme.accentText) }
        else if (song.favorite) Glyph(Icons.HeartFill, 16.dp, theme.accentText)
        if (columns.time) Label(formatTime(song.durationMs), Modifier.widthIn(min = 48.dp), size = 13.sp, color = theme.text2, align = TextAlign.End)
        IconButton(Icons.More, "Opções de ${song.title}", onMenu, iconSize = 20.dp)
    }
}

@Composable
fun CollectionRow(item: Collection, onClick: () -> Unit, lit: Boolean = false, sub: String = count(item.songs.size), first: Boolean = false, last: Boolean = false, icon: @Composable () -> Unit = {}) {
    val theme = LocalTheme.current
    Row(Modifier.row(false, lit, first, last, onClick), verticalAlignment = Alignment.CenterVertically) {
        Mosaic(item.covers, 48.dp, 11.dp, Modifier.size(48.dp))
        Column(Modifier.weight(1f).padding(horizontal = 12.dp), Arrangement.spacedBy(1.dp)) {
            Label(item.name, size = 15.sp, weight = FontWeight.SemiBold)
            Label(sub, size = 13.sp, color = theme.text2)
        }
        icon()
    }
}

/** Álbum ou playlist em grade. */
@Composable
private fun CollectionCard(item: Collection, lit: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val theme = LocalTheme.current
    Column(modifier.press(null, onClick = onClick), Arrangement.spacedBy(2.dp)) {
        val radius = if (theme.look == ORIGINAL) 12.dp else if (theme.look == EXPRESSIVE) 28.dp else 22.dp
        Mosaic(item.covers, 170.dp, radius, Modifier.fillMaxWidth().aspectRatio(1f))
        Label(item.name, Modifier.padding(top = 6.dp), size = 14.5.sp, weight = FontWeight.SemiBold, color = if (lit) theme.accentText else theme.text)
        Label(if (item.id != null) count(item.songs.size) else item.artist, size = 13.sp, color = theme.text2)
    }
}

fun count(n: Int) = if (n == 1) "1 música" else "$n músicas"

private val TABS = listOf("Músicas", "Álbuns", "Artistas", "Pastas", "Favoritas", "Playlists")

/** Título de uma tela, igual em todas. */
@Composable
fun Title(text: String) = Label(text, Modifier.padding(20.dp, 10.dp, 20.dp, 4.dp), size = 28.sp, weight = FontWeight.ExtraBold)

/** Tocar, Aleatório e a ordem: rolam junto com a lista. */
@Composable
private fun Actions(app: AppState, ids: List<Long>) {
    val theme = LocalTheme.current
    Row(Modifier.fillMaxWidth().padding(bottom = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        ActionButton("Tocar", { app.playAll(ids) }, icon = Icons.Play)
        ActionButton("Aleatório", { app.shuffleAll(ids) }, icon = Icons.Shuffle, soft = true)
        Spacer(Modifier.weight(1f))
        val now = ORDERS.first { it.first == app.prefs.order }.second
        Row(
            Modifier.height(48.dp).press("Ordem da lista: $now. Tocar para mudar", onClick = app::nextOrder).padding(horizontal = 6.dp),
            Arrangement.spacedBy(6.dp), Alignment.CenterVertically,
        ) {
            Glyph(Icons.Order, 18.dp)
            Label(now.replaceFirstChar(Char::uppercase), weight = FontWeight.SemiBold, color = theme.text2)
        }
    }
}

@Composable
fun LibraryScreen(app: AppState, nav: Nav, room: Room, permission: Permission) {
    Column(Modifier.fillMaxSize().padding(top = room.top)) {
        Title("Sua Biblioteca")
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = room.side - 2.dp), Arrangement.spacedBy(2.dp)) {
            TABS.forEachIndexed { i, name -> TabLabel(name, nav.libraryTab == i) { nav.libraryTab = i } }
        }
        Spacer(Modifier.height(6.dp))
        when {
            !permission.granted -> Empty(
                Icons.Library, "Suas músicas, só no aparelho",
                "O Prelude Player precisa de permissão para encontrar as músicas salvas aqui.", "Permitir", permission.ask,
            )
            app.songs.isEmpty() -> if (app.scanning || !app.ready) {
                Empty(Icons.Search, "Procurando músicas…", "", null) {}
            } else {
                Empty(Icons.Tracks, "Nenhuma música encontrada", "Copie músicas para a pasta Music e procure de novo.", "Procurar de novo", app::refresh)
            }
            nav.libraryTab == 0 -> SongList(app, nav, app.songs, room, rail = true)
            nav.libraryTab == 1 -> Collections(app.albums, room, nav, rail = true, grid = true)
            nav.libraryTab == 2 -> Collections(app.artists, room, nav, rail = true)
            nav.libraryTab == 3 -> Collections(app.folders, room, nav, rail = true)
            nav.libraryTab == 4 -> if (app.favorites.isEmpty()) {
                Empty(Icons.Heart, "Nada favoritado ainda", "Toque no coração enquanto uma música toca.", null) {}
            } else {
                SongList(app, nav, app.favorites, room, rail = true)
            }
            else -> Collections(app.playlists, room, nav, grid = true) {
                item(key = "nova") {
                    ActionButton("Nova playlist", { nav.draft = Draft(null, "", emptyList(), null, null) }, Modifier.padding(bottom = 8.dp), icon = Icons.Plus, soft = true)
                }
            }
        }
    }
}

@Composable
private fun Collections(
    items: List<Collection>, room: Room, nav: Nav,
    /** Lateral de A a Z; as playlists ficam na ordem em que foram criadas. */
    rail: Boolean = false,
    grid: Boolean = false,
    head: LazyListScope.() -> Unit = {},
) {
    val state = rememberLazyListState()
    var lit by remember { mutableStateOf<String?>(null) }
    val behind = rememberBehind()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val space = if (maxWidth >= 430.dp) 18.dp else 14.dp
        val across = if (!grid) 1 else maxOf(2, ((maxWidth - room.side * 2 - 12.dp + space) / (164.dp + space)).toInt())
        LazyColumn(
            if (rail) Modifier.fillMaxSize().behindGlass(behind) else Modifier.fillMaxSize(), state,
            contentPadding = PaddingValues(room.side, 4.dp, if (rail) maxOf(26.dp, room.side) else room.side, room.bottom),
        ) {
            head()
            if (grid) {
                items(items.chunked(across), key = { row -> row[0].id ?: "${row[0].name}/${row[0].artist}" }) { row ->
                    Row(Modifier.padding(4.dp, 0.dp, 4.dp, 20.dp), Arrangement.spacedBy(space)) {
                        row.forEach { CollectionCard(it, rail && it.letter == lit, Modifier.weight(1f)) { nav.open(it) } }
                        repeat(across - row.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            } else {
                itemsIndexed(items, key = { _, it -> it.name }) { i, it ->
                    CollectionRow(it, { nav.open(it) }, lit = rail && it.letter == lit, sub = it.path, first = i == 0, last = i == items.lastIndex) {
                        if (it.kind != Kind.ARTIST) Label(count(it.songs.size), Modifier.padding(end = 12.dp), size = 13.sp, color = LocalTheme.current.text2)
                    }
                }
            }
        }
        if (rail) LetterRail(remember(items) { items.map { it.letter } }, state, room.bottom, behind, perRow = across) { lit = it }
    }
}

@Composable
fun NewPlaylist(app: AppState, with: List<Long>, done: () -> Unit = {}) {
    var name by remember { mutableStateOf("") }
    Field(name, { name = it }, "Nova playlist", Icons.Plus, action = ImeAction.Done) {
        if (name.isNotBlank()) { app.createPlaylist(name, with); done() }
        name = ""
    }
}

@Composable
fun SongList(app: AppState, nav: Nav, songs: List<Song>, room: Room, rail: Boolean = false, before: () -> Unit = {}) {
    val state = rememberLazyListState()
    val ids = remember(songs) { songs.map { it.id } }
    var lit by remember { mutableStateOf<String?>(null) }
    if (rail) {
        // Outra ordem é outra lista: volta para o começo.
        var order by remember { mutableStateOf(app.prefs.order) }
        LaunchedEffect(songs) {
            if (order != app.prefs.order) {
                order = app.prefs.order
                state.scrollToItem(0)
            }
        }
    }
    val behind = rememberBehind()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val columns = Columns(maxWidth)
        LazyColumn(
            if (rail) Modifier.fillMaxSize().behindGlass(behind) else Modifier.fillMaxSize(), state,
            contentPadding = PaddingValues(room.side, 4.dp, if (rail) maxOf(26.dp, room.side) else room.side, room.bottom),
        ) {
            if (rail) item(key = "acoes", contentType = 1) { Actions(app, ids) }
            itemsIndexed(songs, key = { _, s -> s.id }, contentType = { _, _ -> 0 }) { i, song ->
                SongRow(app, song, { before(); app.play(ids, i) }, { nav.options(song) }, columns, lit = rail && song.letter == lit, first = i == 0, last = i == songs.lastIndex)
            }
        }
        if (rail) LetterRail(remember(songs) { songs.map { it.letter } }, state, room.bottom, behind, skip = 1) { lit = it }
    }
}

@Composable
fun Empty(icon: ImageVector, title: String, text: String, action: String?, onClick: () -> Unit) {
    val theme = LocalTheme.current
    Column(
        Modifier.fillMaxSize().padding(horizontal = 36.dp).padding(bottom = 120.dp),
        Arrangement.spacedBy(10.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Glyph(icon, 40.dp, theme.accentText)
        Label(title, size = 17.sp, weight = FontWeight.Bold, align = TextAlign.Center, lines = 2)
        if (text.isNotEmpty()) Label(text, color = theme.text2, align = TextAlign.Center, lines = 4)
        if (action != null) ActionButton(action, onClick, Modifier.padding(top = 8.dp))
    }
}

@Composable
fun SearchScreen(app: AppState, nav: Nav, room: Room) {
    val theme = LocalTheme.current
    var hits by remember { mutableStateOf<List<Song>>(emptyList()) }
    val query = nav.query
    LaunchedEffect(query, app.songs) { hits = if (query.isBlank()) emptyList() else app.search(query) }
    // O campo fica embaixo, em SearchBar, e sobe com o teclado.
    Column(Modifier.fillMaxSize().padding(top = room.top)) {
        Title("Buscar")
        when {
            query.isBlank() -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(room.side, 0.dp, room.side, room.bottom)) {
                if (app.searches.isNotEmpty()) {
                    item {
                        Row(Modifier.fillMaxWidth().padding(start = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                            Label("Buscas recentes", Modifier.weight(1f), size = 15.sp, weight = FontWeight.Bold)
                            Box(Modifier.height(48.dp).press(null) { app.forgetSearch(null) }.padding(horizontal = 8.dp), Alignment.Center) {
                                Label("Apagar tudo", size = 13.sp, color = theme.accentText, weight = FontWeight.SemiBold)
                            }
                        }
                    }
                }
                items(app.searches, key = { it }) { text ->
                    Row(Modifier.fillMaxWidth().height(52.dp).press(null) { nav.query = text }.padding(start = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Glyph(Icons.History, 20.dp)
                        Label(text, Modifier.weight(1f).padding(horizontal = 12.dp), size = 15.sp)
                        IconButton(Icons.Close, "Apagar $text", { app.forgetSearch(text) }, iconSize = 17.dp)
                    }
                }
            }
            hits.isEmpty() -> Empty(Icons.Search, "Nada encontrado", "Tente outra palavra. Acentos não fazem diferença.", null) {}
            else -> SongList(app, nav, hits, room) { app.rememberSearch(query) }
        }
    }
}
