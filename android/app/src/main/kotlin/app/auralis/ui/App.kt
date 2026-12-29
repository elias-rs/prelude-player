package app.auralis.ui

import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.*
import androidx.compose.ui.layout.*
import androidx.compose.ui.platform.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import app.auralis.AppState
import kotlin.math.*
import uniffi.auralis_ffi.Collection
import uniffi.auralis_ffi.Song
import uniffi.auralis_ffi.formatTime

enum class Tab(val label: String, val icon: ImageVector) {
    Library("Biblioteca", Icons.Library), Search("Buscar", Icons.Search), Online("Recursos Online", Icons.Globe), Settings("Ajustes", Icons.Settings)
}

/** Na barra do celular cabem três; os Recursos Online ficam dentro de Ajustes. */
private val BAR = listOf(Tab.Library, Tab.Search, Tab.Settings)

/** O que o menu aberto vai tocar, guardar ou favoritar: uma música ou várias. */
class Picked(val title: String, val cover: String?, val songs: List<Long>, val song: Song? = null)

class Permission(val granted: Boolean, val ask: () -> Unit)

/** Onde o usuário está. Sobrevive a girar ou dobrar a tela porque mora fora dela. */
@Stable
class Nav {
    var tab by mutableStateOf(Tab.Library)
    var libraryTab by mutableIntStateOf(0)
    var detail by mutableStateOf<Collection?>(null)
    var player by mutableStateOf(false)
    /** O que está no lugar da capa. */
    var face by mutableStateOf(Face.Cover)
    /** Tela larga: o player fica sempre à vista, ao lado da biblioteca. */
    var split by mutableStateOf(false)
    /** Playlist em edição; nada muda até salvar. */
    var draft by mutableStateOf<Draft?>(null)
    /** Música com o menu "⋮" ou "+" aberto. */
    var menu by mutableStateOf<Picked?>(null)
        private set
    /** O menu mostra as playlists em vez das opções. */
    var adding by mutableStateOf(false)
        private set
    var query by mutableStateOf("")
    /** Último toque: no tablet, o menu abre junto dele. */
    internal var touch = Offset.Zero

    fun open(item: Collection) { draft = null; detail = item }
    fun options(song: Song) { adding = false; menu = picked(song) }
    fun addTo(song: Song) { adding = true; menu = picked(song) }
    fun addTo(item: Collection) { adding = true; menu = Picked(item.name, item.covers.firstOrNull(), item.songs) }
    private fun picked(song: Song) = Picked(song.title, song.cover, listOf(song.id), song)
    fun closeMenu() { menu = null }

    fun go(to: Tab) {
        // Tocar de novo na aba atual volta ao início dela.
        if (tab == to) detail = null
        draft = null
        tab = to
        player = false
    }

    fun edit(app: AppState, list: Collection, adding: Boolean = false) = app.withSongs(list.songs) {
        draft = Draft(list.id, list.name, it, list.coverSong, list.photo).also { d -> d.adding = adding }
    }

    /** O mesmo botão mostra e esconde. */
    fun toggle(face: Face) { this.face = if (this.face == face) Face.Cover else face }

    private val faceOpen get() = face != Face.Cover && (player || split)

    val canBack get() = menu != null || faceOpen || player || draft != null || detail != null || tab != Tab.Library

    fun back() {
        val edit = draft
        when {
            menu != null -> closeMenu()
            faceOpen -> face = Face.Cover
            player -> player = false
            edit != null -> if (edit.adding) edit.adding = false else draft = null
            detail != null -> detail = null
            // No celular, os Recursos Online se abrem de dentro de Ajustes.
            tab == Tab.Online && !split -> tab = Tab.Settings
            else -> tab = Tab.Library
        }
    }
}

/** Dobra do aparelho meio aberto; [vertical] = divide a tela em esquerda e direita. */
class Fold(val vertical: Boolean)

val LocalFold = staticCompositionLocalOf<Fold?> { null }

/** Faixa sem nada em cima da dobra. */
val HINGE = 28.dp

private enum class Shape4 { Phone, Portrait, Landscape, Book }

@Composable
fun AuralisUi(app: AppState, nav: Nav, covers: Covers, platform: Platform, permission: Permission, about: String, icon: Painter) {
    val dark = if (app.prefs.autoTheme) isSystemInDarkTheme() else app.prefs.dark
    AuralisTheme(dark, app.prefs.look, app.colors, covers, platform) {
        val fold = platform.fold()
        BoxWithConstraints(
            Modifier.fillMaxSize().pointerInput(Unit) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        if (event.type == PointerEventType.Press) event.changes.firstOrNull()?.let { nav.touch = it.position }
                    }
                }
            },
        ) {
            val shape = when {
                maxWidth < 600.dp || maxHeight < 480.dp -> Shape4.Phone
                fold?.vertical == true -> Shape4.Book
                maxWidth >= 840.dp -> Shape4.Landscape
                else -> Shape4.Portrait
            }
            SideEffect { nav.split = shape == Shape4.Landscape || shape == Shape4.Book }
            val screen = rememberBehind()
            val holder = rememberSaveableStateHolder()
            // A mesma tela muda de lugar ao girar ou dobrar: a rolagem não se perde.
            val latest by rememberUpdatedState(permission)
            val screens = remember { movableContentOf { room: Room -> Screens(app, nav, holder, room, latest, about, icon) } }
            val scene = rememberBehind()
            CompositionLocalProvider(LocalFold provides fold, LocalScene provides scene) {
                Box(Modifier.fillMaxSize().behindGlass(screen)) {
                    Box(Modifier.fillMaxSize().behindGlass(scene)) {
                        if (LocalTheme.current.look == LIQUID) Backdrop(app, Face.Cover, calm = true) else Ambient(app)
                    }
                    when (shape) {
                        Shape4.Phone -> PhoneLayout(app, nav, screens)
                        Shape4.Portrait -> PortraitLayout(app, nav, screens)
                        Shape4.Landscape -> LandscapeLayout(app, nav, screens)
                        Shape4.Book -> BookLayout(app, nav, screens)
                    }
                    FullPlayer(app, nav, shape != Shape4.Phone)
                }
                if (shape == Shape4.Phone) SongSheet(app, nav, screen) else SongPopup(app, nav, screen, maxWidth, maxHeight)
                Toast(app.message, app.undo, screen)
            }
        }
    }
}

/** Espaço que as telas deixam livre: barras do sistema e peças que flutuam. */
@Immutable
data class Room(val top: Dp, val bottom: Dp, val side: Dp = 14.dp)

@Composable
private fun Screens(app: AppState, nav: Nav, holder: SaveableStateHolder, room: Room, permission: Permission, about: String, icon: Painter) {
    val detail = nav.detail
    val draft = nav.draft
    // Cada tela guarda a própria rolagem.
    val key = when {
        draft != null -> "edita"
        nav.tab != Tab.Library -> nav.tab.name
        detail != null -> "item-${detail.id}-${detail.name}"
        else -> "biblioteca-${nav.libraryTab}"
    }
    holder.SaveableStateProvider(key) {
        when {
            draft != null -> EditorScreen(app, nav, draft, room)
            nav.tab == Tab.Search -> SearchScreen(app, nav, room)
            nav.tab == Tab.Online -> OnlineScreen(app, nav, room)
            nav.tab == Tab.Settings -> SettingsScreen(app, nav, room, about, icon)
            detail != null -> DetailScreen(app, nav, detail, room)
            else -> LibraryScreen(app, nav, room, permission)
        }
    }
}

private typealias Content = @Composable (Room) -> Unit

private val bars @Composable get() = WindowInsets.systemBars.union(WindowInsets.displayCutout)

@Composable
private fun typing() = WindowInsets.ime.getBottom(LocalDensity.current) > 0

private val slide = spring<IntOffset>(dampingRatio = 0.86f, stiffness = 380f)

// ---------- Celular ----------

@Composable
private fun BoxScope.PhoneLayout(app: AppState, nav: Nav, screens: Content) {
    val hasSong = app.current != null
    val flat = LocalTheme.current.look == ORIGINAL
    val list = rememberBehind()
    val typing = typing()
    val safe = WindowInsets.safeDrawing.asPaddingValues()
    val pieces = when {
        typing -> if (nav.tab == Tab.Search && nav.draft == null) 76.dp else 12.dp
        hasSong -> 176.dp
        else -> 88.dp
    }
    Box(Modifier.fillMaxSize().behindGlass(list).windowInsetsPadding(bars.only(WindowInsetsSides.Horizontal))) {
        // A lista passa por baixo das barras, até o fim da tela.
        screens(Room(safe.calculateTopPadding(), safe.calculateBottomPadding() + pieces))
    }
    val side = if (flat) WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal) else WindowInsets.safeDrawing
    Column(
        Modifier.align(Alignment.BottomCenter).windowInsetsPadding(side)
            .then(if (flat) Modifier else Modifier.padding(10.dp, 8.dp)).widthIn(max = 560.dp),
        Arrangement.spacedBy(if (flat) 0.dp else 8.dp),
    ) {
        AnimatedVisibility(hasSong && !typing, enter = fadeIn() + slideInVertically { it / 2 }, exit = fadeOut()) { MiniPlayer(app, nav, list) }
        val foot = if (flat) safe.calculateBottomPadding() else 0.dp
        if (nav.tab == Tab.Search && nav.draft == null) SearchBar(app, nav, list, foot) else if (!typing) NavBar(nav, list, foot)
    }
}

/** O player de tela inteira; arrastar para baixo recolhe. */
@Composable
private fun FullPlayer(app: AppState, nav: Nav, large: Boolean) {
    AnimatedVisibility(nav.player, enter = slideInVertically(slide) { it }, exit = slideOutVertically(spring(stiffness = 420f)) { it }) {
        var drag by remember { mutableFloatStateOf(0f) }
        Box(
            Modifier.fillMaxSize()
                .graphicsLayer { translationY = drag }
                .draggable(
                    rememberDraggableState { d -> drag = (drag + d).coerceAtLeast(0f) },
                    Orientation.Vertical,
                    onDragStopped = { speed ->
                        if (drag > 320f || speed > 1400f) {
                            nav.player = false
                        } else {
                            animate(drag, 0f, animationSpec = spring(dampingRatio = 0.7f)) { v, _ -> drag = v }
                        }
                    },
                ),
        ) {
            Backdrop(app, nav.face)
            Box(Modifier.fillMaxSize().windowInsetsPadding(bars)) {
                NowPlaying(app, nav, if (large) Place.Full else Place.Phone) { nav.player = false }
            }
        }
    }
}

// ---------- Tablet em pé: navegação e mini-player numa doca só ----------

@Composable
private fun BoxScope.PortraitLayout(app: AppState, nav: Nav, screens: Content) {
    val theme = LocalTheme.current
    val flat = theme.look == ORIGINAL
    val list = rememberBehind()
    val typing = typing()
    val searching = nav.tab == Tab.Search && nav.draft == null
    val safe = WindowInsets.safeDrawing.asPaddingValues()
    Box(Modifier.fillMaxSize().behindGlass(list).windowInsetsPadding(bars.only(WindowInsetsSides.Horizontal))) {
        screens(Room(safe.calculateTopPadding() + 6.dp, safe.calculateBottomPadding() + if (searching && !typing) 176.dp else 116.dp, 24.dp))
    }
    val foot = if (flat) safe.calculateBottomPadding() else 0.dp
    Column(
        Modifier.align(Alignment.BottomCenter)
            .windowInsetsPadding(if (flat) WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal) else WindowInsets.safeDrawing)
            .then(if (flat) Modifier else Modifier.padding(20.dp, 0.dp, 20.dp, 14.dp)).fillMaxWidth(),
        Arrangement.spacedBy(if (flat) 0.dp else 8.dp),
    ) {
        if (searching) {
            if (!typing && app.current != null) MiniPlayer(app, nav, list)
            SearchBar(app, nav, list, foot)
        } else if (!typing) {
            Row(
                Modifier.fillMaxWidth().glass(list, if (flat) RectangleShape else RoundedCornerShape(38.dp), Glass.Neutral)
                    .padding(if (flat) 12.dp else 6.dp, 6.dp).padding(bottom = foot),
                Arrangement.spacedBy(6.dp), Alignment.CenterVertically,
            ) {
                Row(Modifier.width(if (app.current == null) 420.dp else 280.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    BAR.forEach { NavItem(it, nav, Modifier.weight(1f)) }
                }
                if (app.current != null) MiniPlayer(app, nav, null, Modifier.weight(1f))
            }
        }
    }
}

// ---------- Tablet deitado: trilho, conteúdo e player fixo à direita ----------

@Composable
private fun LandscapeLayout(app: AppState, nav: Nav, screens: Content) {
    val flat = LocalTheme.current.look == ORIGINAL
    val gap = if (flat) 0.dp else 14.dp
    Row(
        Modifier.fillMaxSize().windowInsetsPadding(if (flat) bars.only(WindowInsetsSides.Horizontal) else bars).padding(horizontal = gap)
            .padding(bottom = gap, top = if (flat) 0.dp else 8.dp),
        Arrangement.spacedBy(if (flat) 0.dp else 8.dp),
    ) {
        Rail(app, nav)
        Box(Modifier.weight(1f).fillMaxHeight()) { WithSearch(app, nav, screens) }
        Panel(app, nav, Modifier.width(if (flat) 350.dp else 340.dp))
    }
}

/** Conteúdo ao lado do player: a busca, quando aberta, fica embaixo dele. */
@Composable
private fun BoxScope.WithSearch(app: AppState, nav: Nav, screens: Content, foot: Dp = 24.dp) {
    val list = rememberBehind()
    val searching = nav.tab == Tab.Search && nav.draft == null
    Box(Modifier.fillMaxSize().imePadding()) {
        Box(Modifier.fillMaxSize().behindGlass(list)) { screens(Room(0.dp, if (searching) 84.dp + foot else foot, 18.dp)) }
        if (searching) Box(Modifier.align(Alignment.BottomCenter).padding(18.dp, 10.dp).padding(bottom = foot - 24.dp)) { SearchBar(app, nav, list) }
    }
}

@Composable
private fun Panel(app: AppState, nav: Nav, modifier: Modifier) {
    val theme = LocalTheme.current
    val flat = theme.look == ORIGINAL
    val shape = if (flat) RectangleShape else RoundedCornerShape(34.dp)
    Box(modifier.fillMaxHeight().clip(shape).background(theme.panel).border(1.dp, theme.border, shape)) {
        if (theme.look != LIQUID) Backdrop(app, nav.face, Modifier.alpha(0.8f))
        Box(Modifier.fillMaxSize().then(if (flat) Modifier.windowInsetsPadding(bars.only(WindowInsetsSides.Vertical)) else Modifier).padding(vertical = 4.dp)) {
            NowPlaying(app, nav, Place.Panel, null)
        }
    }
}

/** Fechado, ícones e capas; aberto, nomes e playlists. A escolha fica guardada. */
@Composable
private fun Rail(app: AppState, nav: Nav) {
    val theme = LocalTheme.current
    val flat = theme.look == ORIGINAL
    val wide = app.prefs.rail
    val width by animateDpAsState(if (wide) 236.dp else 84.dp, spring(stiffness = 420f))
    val shape = if (flat) RectangleShape else RoundedCornerShape(30.dp)
    Column(
        Modifier.width(width).fillMaxHeight().clip(shape).background(theme.bar).border(1.dp, theme.border, shape)
            .then(if (flat) Modifier.windowInsetsPadding(bars.only(WindowInsetsSides.Vertical)) else Modifier).padding(10.dp),
        Arrangement.spacedBy(6.dp), if (wide) Alignment.Start else Alignment.CenterHorizontally,
    ) {
        IconButton(Icons.Menu, if (wide) "Recolher o menu" else "Expandir o menu", { app.edit(app.prefs.copy(rail = !wide)) }, tint = theme.text)
        Tab.entries.forEach { tab ->
            if (!wide) NavItem(tab, nav, Modifier.fillMaxWidth(), short = true) else {
                val on = nav.tab == tab
                Row(
                    Modifier.fillMaxWidth().height(48.dp).press(null, role = Role.Tab) { nav.go(tab) }
                        .semantics { stateDescription = if (on) "Selecionado" else "" }
                        .background(if (on) theme.selected else Color.Transparent, RoundedCornerShape(16.dp)).padding(horizontal = 14.dp),
                    Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
                ) {
                    Glyph(tab.icon, 22.dp, if (on) theme.text else theme.text2)
                    Label(tab.label, size = 15.sp, weight = FontWeight.SemiBold, color = if (on) theme.text else theme.text2)
                }
            }
        }
        if (app.playlists.isEmpty()) return@Column
        if (wide) Label("Playlists", Modifier.padding(12.dp, 14.dp, 12.dp, 4.dp), size = 13.sp, weight = FontWeight.SemiBold, color = theme.text2)
        else Box(Modifier.padding(vertical = 4.dp).fillMaxWidth().height(1.dp).background(theme.border))
        LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            items(app.playlists, key = { it.id ?: 0L }) { list ->
                val on = nav.tab == Tab.Library && nav.detail?.id == list.id
                Row(
                    Modifier.fillMaxWidth().press("Playlist ${list.name}") { nav.go(Tab.Library); nav.open(list) }
                        .background(if (on) theme.selected else Color.Transparent, RoundedCornerShape(16.dp)).padding(6.dp),
                    if (wide) Arrangement.spacedBy(12.dp) else Arrangement.Center, Alignment.CenterVertically,
                ) {
                    Mosaic(list.covers, 44.dp, 12.dp, Modifier.size(44.dp))
                    if (wide) Column(Modifier.weight(1f)) {
                        Label(list.name, weight = FontWeight.SemiBold)
                        Label(count(list.songs.size), size = 13.sp, color = theme.text2)
                    }
                }
            }
        }
    }
}

// ---------- Dobrável meio aberto, como um livro: uma peça de cada lado da dobra ----------

@Composable
private fun BookLayout(app: AppState, nav: Nav, screens: Content) {
    val list = rememberBehind()
    val searching = nav.tab == Tab.Search && nav.draft == null
    Row(Modifier.fillMaxSize().windowInsetsPadding(bars.only(WindowInsetsSides.Vertical))) {
        Box(Modifier.weight(1f).fillMaxHeight()) {
            Box(Modifier.fillMaxSize().behindGlass(list)) { WithSearch(app, nav, screens, if (searching) 24.dp else 90.dp) }
            if (!searching && !typing()) Box(Modifier.align(Alignment.BottomCenter).padding(12.dp, 8.dp)) { NavBar(nav, list, 0.dp, float = true) }
        }
        Spacer(Modifier.width(HINGE))
        Panel(app, nav, Modifier.weight(1f).padding(0.dp, 8.dp, 12.dp, 12.dp))
    }
}

// ---------- Peças ----------

@Composable
private fun NavBar(nav: Nav, behind: Behind, foot: Dp, float: Boolean = false) {
    val theme = LocalTheme.current
    val flat = theme.look == ORIGINAL && !float
    val shape = if (flat) RectangleShape else if (theme.look == EXPRESSIVE) RoundedCornerShape(26.dp) else CircleShape
    Row(
        Modifier.fillMaxWidth().glass(behind, shape, Glass.Neutral).padding(bottom = foot).height(64.dp).padding(horizontal = 8.dp),
        Arrangement.SpaceEvenly, Alignment.CenterVertically,
    ) { BAR.forEach { NavItem(it, nav, Modifier.weight(1f)) } }
}

@Composable
private fun NavItem(tab: Tab, nav: Nav, modifier: Modifier, short: Boolean = false) {
    val theme = LocalTheme.current
    val on = nav.tab == tab || tab == Tab.Settings && nav.tab == Tab.Online && !nav.split
    Column(
        modifier.height(56.dp).press(null, role = Role.Tab) { nav.go(tab) }.semantics { stateDescription = if (on) "Selecionado" else "" },
        Arrangement.spacedBy(3.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(56.dp, 30.dp).background(if (on) theme.selected else Color.Transparent, CircleShape), Alignment.Center) {
            Glyph(tab.icon, 22.dp, if (on) theme.text else theme.text2)
        }
        Label(if (short && tab == Tab.Online) "Online" else tab.label, size = 12.sp, weight = FontWeight.SemiBold, color = if (on) theme.text else theme.text2)
    }
}

/** Busca: voltar e o campo, embaixo, ao alcance do polegar. O teclado só abre ao tocar nele. */
@Composable
private fun SearchBar(app: AppState, nav: Nav, behind: Behind, foot: Dp = 0.dp) {
    val theme = LocalTheme.current
    val flat = theme.look == ORIGINAL
    val focus = LocalFocusManager.current
    Row(
        (if (flat) Modifier.background(theme.bar).padding(12.dp, 8.dp).padding(bottom = foot) else Modifier).fillMaxWidth().widthIn(max = 640.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        Box(Modifier.size(56.dp).glass(behind, CircleShape, Glass.Neutral), Alignment.Center) {
            IconButton(Icons.Back, "Voltar", { focus.clearFocus(); nav.go(Tab.Library) }, tint = theme.text)
        }
        Box(Modifier.weight(1f).height(56.dp).glass(behind, CircleShape, Glass.Neutral), Alignment.Center) {
            Field(nav.query, { nav.query = it }, "Músicas, artistas, álbuns", Icons.Search, bare = true) {
                app.rememberSearch(nav.query)
                focus.clearFocus()
            }
        }
    }
}

/** [behind] nulo: dentro da doca do tablet, sem vidro próprio. */
@Composable
private fun MiniPlayer(app: AppState, nav: Nav, behind: Behind?, modifier: Modifier = Modifier) {
    val theme = LocalTheme.current
    val song = app.current ?: return
    val open by rememberUpdatedState { nav.player = true }
    val shape = if (behind == null) RoundedCornerShape(32.dp)
    else if (theme.look == ORIGINAL) RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp) else RoundedCornerShape(26.dp)
    Column(
        modifier.fillMaxWidth()
            .pointerInput(Unit) { detectVerticalDragGestures { _, d -> if (d < -6f) open() } }
            .press("Abrir o player: ${song.title}") { open() }
            .then(if (behind == null) Modifier.background(theme.selected.copy(alpha = theme.selected.alpha * 0.6f), shape) else Modifier.glass(behind, shape, Glass.Tinted))
            .padding(start = 8.dp, top = 6.dp, end = 4.dp, bottom = 4.dp),
    ) {
        Row(Modifier.fillMaxWidth().height(48.dp), verticalAlignment = Alignment.CenterVertically) {
            Cover(song.cover, 42.dp, 21.dp, Modifier.size(42.dp))
            Column(Modifier.weight(1f).padding(start = 10.dp, end = 4.dp), Arrangement.spacedBy(1.dp)) {
                Label(song.title, weight = FontWeight.SemiBold)
                Label(song.artist, size = 12.5.sp, color = theme.text2)
            }
            IconButton(Icons.Plus, "Adicionar à playlist", { nav.addTo(song) }, Modifier.width(42.dp), iconSize = 21.dp)
            IconButton(Icons.Prev, "Anterior", app::prev, Modifier.width(42.dp), iconSize = 23.dp, tint = theme.text)
            PlayButton(app.playing, app::toggle, 44.dp)
            IconButton(Icons.Next, "Próxima", app::next, Modifier.width(42.dp), iconSize = 23.dp, tint = theme.text)
        }
        // Só mostra o andamento: tocar aqui abre o player, como no resto da peça.
        Wave(app::progress, app.playing, Modifier.padding(start = 6.dp, end = 10.dp), height = 22.dp)
    }
}

@Composable
private fun BoxScope.Toast(text: String?, undo: (() -> Unit)?, behind: Behind) {
    val theme = LocalTheme.current
    var last by remember { mutableStateOf("") }
    var action by remember { mutableStateOf<(() -> Unit)?>(null) }
    if (text != null) { last = text; action = undo }
    AnimatedVisibility(
        text != null, Modifier.align(Alignment.TopCenter).windowInsetsPadding(WindowInsets.safeDrawing).padding(16.dp),
        enter = fadeIn() + slideInVertically { -it }, exit = fadeOut() + slideOutVertically { -it },
    ) {
        Row(
            Modifier.semantics { liveRegion = LiveRegionMode.Polite }.glass(behind, CircleShape, Glass.Menu).padding(start = 18.dp, end = if (action != null) 6.dp else 18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Label(last, Modifier.weight(1f, fill = false).padding(vertical = 11.dp), size = 13.sp, weight = FontWeight.SemiBold)
            action?.let {
                Box(Modifier.height(48.dp).press(null, onClick = it).padding(horizontal = 14.dp), Alignment.Center) {
                    Label("Desfazer", size = 13.sp, weight = FontWeight.ExtraBold, color = theme.accentText)
                }
            }
        }
    }
}
