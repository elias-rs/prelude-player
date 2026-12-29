package app.auralis

import android.content.ContentUris
import android.content.Context
import android.os.Build
import android.provider.MediaStore
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.auralis_ffi.Colors
import uniffi.auralis_ffi.Found
import uniffi.auralis_ffi.Song
import uniffi.auralis_ffi.coverColors

/** As músicas que o Android já indexou. */
class MediaSource(private val context: Context, private val covers: MediaCovers) : Source {

    override suspend fun scan(): List<Found> = withContext(Dispatchers.IO) {
        val audio = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
        @Suppress("DEPRECATION") // o caminho é a identidade estável da música
        val columns = arrayOf(
            MediaStore.Audio.Media._ID, MediaStore.Audio.Media.DATA, MediaStore.Audio.Media.TITLE,
            MediaStore.Audio.Media.ARTIST, MediaStore.Audio.Media.ALBUM, MediaStore.Audio.Media.ALBUM_ID,
            MediaStore.Audio.Media.DURATION, MediaStore.Audio.Media.TRACK,
            MediaStore.Audio.Media.YEAR,
        )
        val found = ArrayList<Found>()
        context.contentResolver.query(audio, columns, "${MediaStore.Audio.Media.IS_MUSIC} != 0", null, null)?.use { c ->
            while (c.moveToNext()) {
                val path = c.getString(1) ?: continue
                val file = File(path)
                fun tag(i: Int, fallback: String) =
                    c.getString(i)?.takeIf { it.isNotBlank() && it != MediaStore.UNKNOWN_STRING } ?: fallback
                found += Found(
                    uri = path,
                    title = tag(2, file.nameWithoutExtension),
                    artist = tag(3, "Artista desconhecido"),
                    album = tag(4, "Álbum desconhecido"),
                    folder = file.parentFile?.name ?: "Música",
                    durationMs = c.getLong(6).coerceAtLeast(0).toULong(),
                    year = c.getInt(8).coerceAtLeast(0).toUInt(),
                    trackNo = c.getInt(7).coerceAtLeast(0).toUInt(),
                    cover = if (Build.VERSION.SDK_INT >= 29) {
                        ContentUris.withAppendedId(audio, c.getLong(0)).toString()
                    } else {
                        "content://media/external/audio/albumart/${c.getLong(5)}"
                    },
                )
            }
        }
        found
    }

    override suspend fun colors(song: Song): Colors = withContext(Dispatchers.Default) {
        coverColors(covers.pixels(song.cover))
    }
}
