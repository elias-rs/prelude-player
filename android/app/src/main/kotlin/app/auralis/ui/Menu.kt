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

// ---------- Opções da música ----------

@Composable
internal fun BoxScope.SongSheet(app: AppState, nav: Nav, behind: Behind) {
    val menu = nav.menu
    // Guarda o último conteúdo para ele ainda existir durante a animação de saída.
    var last by remember { mutableStateOf<Picked?>(null) }
    if (menu != null) last = menu
    val open = menu != null
    val theme = LocalTheme.current
    // Com a tela dobrada como uma mesa, o painel cabe na metade de baixo.
    val part = if (LocalFold.current?.vertical == false) 0.44f else 0.78f

    AnimatedVisibility(open, enter = fadeIn(), exit = fadeOut()) {
        Box(Modifier.fillMaxSize().background(Color(0x66000000)).press("Fechar painel", onClick = nav::closeMenu))
    }
    AnimatedVisibility(
        open, Modifier.align(Alignment.BottomCenter),
        enter = slideInVertically(spring(dampingRatio = 0.8f, stiffness = 420f)) { it },
        exit = slideOutVertically(spring(stiffness = 500f)) { it },
    ) {
        BoxWithConstraints(Modifier.windowInsetsPadding(WindowInsets.safeDrawing).padding(10.dp).widthIn(max = 560.dp)) {
            Column(
                Modifier.fillMaxWidth().heightIn(max = maxHeight * part)
                    .pointerInput(Unit) { detectVerticalDragGestures { _, d -> if (d > 14f) nav.closeMenu() } }
                    .glass(behind, RoundedCornerShape(30.dp), Glass.Menu)
                    .padding(16.dp, 12.dp),
                Arrangement.spacedBy(8.dp),
            ) {
                Box(Modifier.align(Alignment.CenterHorizontally).size(36.dp, 4.dp).background(theme.track, CircleShape))
                last?.let { SongMenu(app, nav, it) }
            }
        }
    }
}

/** Tablet: uma janela junto do botão que a abriu. */
@Composable
internal fun BoxScope.SongPopup(app: AppState, nav: Nav, behind: Behind, width: Dp, height: Dp) {
    var last by remember { mutableStateOf<Picked?>(null) }
    var at by remember { mutableStateOf(DpOffset.Zero) }
    val density = LocalDensity.current
    val menu = nav.menu
    if (menu != null && last !== menu) {
        last = menu
        at = with(density) { DpOffset(nav.touch.x.toDp(), nav.touch.y.toDp()) }
    }
    if (menu == null && last == null) return
    if (menu != null) Box(Modifier.fillMaxSize().press("Fechar menu", onClick = nav::closeMenu))
    val book = LocalFold.current?.vertical == true
    // Do lado da dobra em que o dedo tocou.
    val (low, high) = when {
        !book -> 12.dp to width - 332.dp
        at.x < width / 2 -> 12.dp to width / 2 - HINGE / 2 - 320.dp
        else -> width / 2 + HINGE / 2 to width - 332.dp
    }
    val x = (at.x - 240.dp).coerceIn(low, maxOf(low, high))
    val top = at.y.coerceIn(24.dp, maxOf(24.dp, height - 400.dp))
    AnimatedVisibility(
        menu != null, Modifier.offset(x, top),
        enter = fadeIn(tween(160)) + scaleIn(tween(220), 0.92f, TransformOrigin(0.8f, 0f)), exit = fadeOut(tween(120)),
    ) {
        DisposableEffect(Unit) { onDispose { if (nav.menu == null) last = null } }
        Column(
            Modifier.width(320.dp).heightIn(max = 380.dp).glass(behind, RoundedCornerShape(if (LocalTheme.current.look == EXPRESSIVE) 28.dp else 22.dp), Glass.Menu).padding(12.dp),
            Arrangement.spacedBy(8.dp),
        ) { last?.let { SongMenu(app, nav, it) } }
    }
}

@Composable
private fun SongMenu(app: AppState, nav: Nav, picked: Picked) {
    val theme = LocalTheme.current
    val song = picked.song
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Cover(picked.cover, 48.dp, 11.dp, Modifier.size(48.dp))
        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
            Label(picked.title, size = 15.sp, weight = FontWeight.SemiBold)
            Label(if (song != null && !nav.adding) song.artist else if (song != null) "Adicionar à playlist" else "Adicionar ${count(picked.songs.size)} à playlist", size = 13.sp, color = theme.text2)
        }
    }
    if (nav.adding || song == null) {
        NewPlaylist(app, picked.songs) { if (song == null) nav.closeMenu() }
        LazyColumn {
            items(app.playlists, key = { it.id ?: 0L }) { list ->
                val inside = remember(list, picked) { list.songs.toHashSet().containsAll(picked.songs) }
                CollectionRow(list, {
                    if (song != null) app.toggleInPlaylist(list, song) else { app.addToPlaylist(list, picked.songs); nav.closeMenu() }
                }) {
                    Box(Modifier.size(48.dp).semantics { contentDescription = if (inside) "Já está na playlist" else "Adicionar" }, Alignment.Center) {
                        Glyph(if (inside) Icons.Check else Icons.Plus, 20.dp, if (inside) theme.accentText else theme.text2)
                    }
                }
            }
        }
        return
    }
    val live = app.songs.firstOrNull { it.id == song.id } ?: song
    Column {
        MenuItem(Icons.Queue, "Tocar a seguir") { app.playNext(song); nav.closeMenu() }
        MenuItem(Icons.Plus, "Adicionar à playlist") { nav.addTo(song) }
        MenuItem(if (live.favorite) Icons.HeartFill else Icons.Heart, if (live.favorite) "Tirar das favoritas" else "Favoritar") {
            app.toggleFavorite(live)
            nav.closeMenu()
        }
        val album = app.albums.firstOrNull { song.id in it.songs }
        if (album != null) MenuItem(Icons.Disc, "Ir para o álbum") {
            nav.closeMenu()
            nav.player = false
            nav.go(Tab.Library)
            nav.open(album)
        }
        val list = nav.detail?.id?.let { id -> app.playlists.firstOrNull { it.id == id } }
        if (list != null && nav.tab == Tab.Library && song.id in list.songs) MenuItem(Icons.Close, "Tirar desta playlist") {
            app.toggleInPlaylist(list, song)
            nav.closeMenu()
        }
    }
}

@Composable
private fun MenuItem(icon: ImageVector, text: String, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().height(48.dp).press(null, onClick = onClick).padding(horizontal = 12.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        Glyph(icon, 20.dp)
        Label(text, size = 15.sp, weight = FontWeight.Medium)
    }
}

