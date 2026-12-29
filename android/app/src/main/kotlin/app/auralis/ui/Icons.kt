package app.auralis.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** Os mesmos ícones do protótipo e do app de PC, montados só quando usados. */
object Icons {
    val Back by icon(stroke = "m15 18-6-6 6-6")
    val Tracks by icon(stroke = "M3 12h2l2.5-6L11 18l3-12 2.5 6H21")
    val Check by icon(stroke = "M20 6 9 17l-5-5")
    val Down by icon(stroke = "m6 9 6 6 6-6")
    val Disc by icon(stroke = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0 -18 0z M9.5 12a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0z")
    val Eq by icon(stroke = "M5 10v4M9 6v12M13 9v6M17 4v16M21 10v4")
    val Folder by icon(stroke = "M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z")
    val Heart by icon(stroke = "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z")
    val HeartFill by icon(fill = "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z")
    val History by icon(stroke = "M3 12a9 9 0 1 0 3-6.7L3 8 M3 3v5h5 M12 7v5l3 2")
    val Library by icon(stroke = "M7.5 4.8a2 2 0 0 1 1.9-1.4h5.2a2 2 0 0 1 1.9 1.4 M5.6 8a2.2 2.2 0 0 1 2.1-1.7h8.6a2.2 2.2 0 0 1 2.1 1.7 M9.3 15.1a2.7 2.7 0 1 0 5.4 0a2.7 2.7 0 1 0 -5.4 0z", fill = "M7 9.5h10a3 3 0 0 1 3 3v5.2a3 3 0 0 1 -3 3h-10a3 3 0 0 1 -3 -3v-5.2a3 3 0 0 1 3 -3z M11.3 15.1a0.7 0.7 0 1 0 1.4 0a0.7 0.7 0 1 0 -1.4 0z")
    val Lyrics by icon(stroke = "M6 4h12a3 3 0 0 1 3 3v10a3 3 0 0 1 -3 3h-12a3 3 0 0 1 -3 -3v-10a3 3 0 0 1 3 -3z M7 9h10M7 13h7M7 17h4")
    val Moon by icon(stroke = "M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79Z")
    val More by icon(fill = "M10.2 5a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0z M10.2 12a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0z M10.2 19a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0z")
    val Next by icon(fill = "M17.7 5.5h0.1a1.2 1.2 0 0 1 1.2 1.2v10.6a1.2 1.2 0 0 1 -1.2 1.2h-0.1a1.2 1.2 0 0 1 -1.2 -1.2v-10.6a1.2 1.2 0 0 1 1.2 -1.2z M5.8 6.2a1 1 0 0 0-1.55.84v9.92a1 1 0 0 0 1.55.84l7.8-4.96a1 1 0 0 0 0-1.68L5.8 6.2Z")
    val Order by icon(stroke = "M4 6h16M4 12h11M4 18h6")
    val Palette by icon(stroke = "M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z", fill = "M13 6.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0z M17 10.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0z M8 7.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0z M6 12.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0z")
    val Pause by icon(fill = "M8.1 5h0.8a1.6 1.6 0 0 1 1.6 1.6v10.8a1.6 1.6 0 0 1 -1.6 1.6h-0.8a1.6 1.6 0 0 1 -1.6 -1.6v-10.8a1.6 1.6 0 0 1 1.6 -1.6z M15.1 5h0.8a1.6 1.6 0 0 1 1.6 1.6v10.8a1.6 1.6 0 0 1 -1.6 1.6h-0.8a1.6 1.6 0 0 1 -1.6 -1.6v-10.8a1.6 1.6 0 0 1 1.6 -1.6z")
    val Play by icon(fill = "M7.5 5.6v12.8c0 .8.85 1.3 1.55.88l10.2-6.4a1.03 1.03 0 0 0 0-1.76l-10.2-6.4A1.03 1.03 0 0 0 7.5 5.6Z")
    val Plus by icon(stroke = "M12 5v14M5 12h14")
    val Prev by icon(fill = "M6.2 5.5h0.1a1.2 1.2 0 0 1 1.2 1.2v10.6a1.2 1.2 0 0 1 -1.2 1.2h-0.1a1.2 1.2 0 0 1 -1.2 -1.2v-10.6a1.2 1.2 0 0 1 1.2 -1.2z M18.2 6.2a1 1 0 0 1 1.55.84v9.92a1 1 0 0 1-1.55.84l-7.8-4.96a1 1 0 0 1 0-1.68l7.8-4.96Z")
    val Queue by icon(stroke = "M4 6h12M4 11h12M4 16h8 M15 17.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0z M20 17.5V12l2.5-.6")
    val Repeat by icon(stroke = "m17 2 4 4-4 4 M3 11v-1a4 4 0 0 1 4-4h14 M7 22l-4-4 4-4 M21 13v1a4 4 0 0 1-4 4H3")
    val RepeatOff by icon(stroke = "m17 2 4 4-4 4 M3 11v-1a4 4 0 0 1 4-4h14 M7 22l-4-4 4-4 M21 13v1a4 4 0 0 1-4 4H3 M4 4 20 20")
    val RepeatOne by icon(stroke = "m17 2 4 4-4 4 M3 11v-1a4 4 0 0 1 4-4h14 M7 22l-4-4 4-4 M21 13v1a4 4 0 0 1-4 4H3 M10.9 10.4 12.4 9.4v5.2")
    val Search by icon(stroke = "M4 11a7 7 0 1 0 14 0a7 7 0 1 0 -14 0z M20 20l-3.5-3.5")
    val Settings by icon(stroke = "M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09c-.66 0-1.25.4-1.51 1Z")
    val Shuffle by icon(stroke = "M16 3h5v5 M4 20 21 3 M21 16v5h-5 M15 15 6 6 M4 4l5 5")
    val Clock by icon(stroke = "M4 13a8 8 0 1 0 16 0a8 8 0 1 0 -16 0z M12 9v4l2.5 2M9 2h6")
    val Expand by icon(stroke = "M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7")
    val Globe by icon(stroke = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0 -18 0z M3 12h18M12 3c2.6 2.6 3.9 5.6 3.9 9s-1.3 6.4-3.9 9c-2.6-2.6-3.9-5.6-3.9-9S9.4 5.6 12 3z")
    val Grip by icon(stroke = "M5 9h14M5 15h14")
    val Menu by icon(stroke = "M4 6h16M4 12h16M4 18h16")
    val Pencil by icon(stroke = "M4 20h4L19 9a2.8 2.8 0 0 0-4-4L4 16v4Z M13.5 6.5l4 4")
    val Zap by icon(stroke = "M13 2 4 14h7l-1 8 9-12h-7l1-8z")
    val Trash by icon(stroke = "M4 7h16M9 7V4.5h6V7M6.5 7l1 13h9l1-13M10 11v5.5M14 11v5.5")
    val Close by icon(stroke = "M18 6 6 18M6 6l12 12")

    private fun icon(stroke: String? = null, fill: String? = null) = lazy(LazyThreadSafetyMode.NONE) {
        val white = SolidColor(Color.White)
        ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f).apply {
            if (stroke != null) {
                addPath(
                    addPathNodes(stroke), stroke = white, strokeLineWidth = 1.85f,
                    strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round,
                )
            }
            if (fill != null) addPath(addPathNodes(fill), fill = white)
        }.build()
    }
}
