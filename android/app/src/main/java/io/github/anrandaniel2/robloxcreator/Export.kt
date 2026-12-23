package io.github.anrandaniel2.robloxcreator

import android.app.Application
import android.content.ContentValues
import android.content.Intent
import android.media.*
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.nio.ByteBuffer
import kotlin.coroutines.coroutineContext
import io.github.anrandaniel2.robloxcreator.aether.Button
import io.github.anrandaniel2.robloxcreator.aether.OutlinedButton
import io.github.anrandaniel2.robloxcreator.aether.AppLinearProgressIndicator

/** One encoder writing one track. The muxer starts when both know their format. */
private class Track(val codec: MediaCodec, private val out: Mux) {
    private val info = MediaCodec.BufferInfo()
    private var track = -1
    private val early = ArrayList<Pair<ByteBuffer, MediaCodec.BufferInfo>>()
    var ended = false
        private set

    /** Takes what the encoder has ready, or all of it at the end. */
    fun drain(toEnd: Boolean) {
        while (!ended) {
            val i = codec.dequeueOutputBuffer(info, if (toEnd) 10_000 else 0)
            when {
                i == MediaCodec.INFO_TRY_AGAIN_LATER -> if (!toEnd) return
                i == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> track = out.add(codec.outputFormat)
                i >= 0 -> {
                    if (info.size > 0 && info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) {
                        val data = codec.getOutputBuffer(i)!!
                        if (out.started) {
                            flush()
                            out.muxer.writeSampleData(track, data, info)
                        } else {
                            val copy = ByteBuffer.allocate(info.size)
                            data.position(info.offset).limit(info.offset + info.size)
                            copy.put(data).flip()
                            early += copy to MediaCodec.BufferInfo().apply { set(0, info.size, info.presentationTimeUs, info.flags) }
                        }
                    }
                    ended = info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0
                    codec.releaseOutputBuffer(i, false)
                }
            }
        }
    }

    fun flush() {
        if (!out.started) return
        early.forEach { (d, i) -> out.muxer.writeSampleData(track, d, i) }
        early.clear()
    }
}

private class Mux(file: File, private val tracks: Int) {
    val muxer = MediaMuxer(file.path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
    private var added = 0
    var started = false
        private set

    fun add(f: MediaFormat): Int = muxer.addTrack(f).also {
        if (++added == tracks) {
            muxer.start()
            started = true
        }
    }
}

/** Films every frame in the engine and encodes it with the phone's codecs. */
suspend fun export(app: Application, resolution: Int, rateOfFrames: Int, progress: (Float) -> Unit): File = withContext(Dispatchers.IO) {
    val job = Native.open(Native.call("export.start".toByteArray(), obj("resolution" to resolution, "fps" to rateOfFrames).toString().toByteArray())) as JSONObject
    val file = File(app.cacheDir, "exports").apply { mkdirs() }.let { File(it, "film.mp4") }
    var video: MediaCodec? = null
    var audio: MediaCodec? = null
    var mux: Mux? = null
    try {
        val (width, height) = job.getJSONArray("size").let { it.getInt(0) to it.getInt(1) }
        val fps = job.getInt("fps")
        val frames = job.getInt("frames")
        val rate = job.getInt("rate")
        val out = Mux(file, 2).also { mux = it }
        video = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC).apply {
            configure(MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height).apply {
                setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible)
                setInteger(MediaFormat.KEY_BIT_RATE, (width * height * fps * 0.16).toInt())
                setInteger(MediaFormat.KEY_FRAME_RATE, fps)
                setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
                setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
                setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
                setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)
            }, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            start()
        }
        audio = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC).apply {
            configure(MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_AAC, rate, 2).apply {
                setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)
                setInteger(MediaFormat.KEY_BIT_RATE, 192_000)
            }, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            start()
        }
        val v = Track(video, out)
        val a = Track(audio, out)
        File(job.getString("pcm")).inputStream().buffered().use { pcm ->
            var fed = 0L // samples a channel
            var spoken = false
            /** Feeds sound up to `until` seconds; all of it when null. */
            fun sound(until: Double?) {
                while (!spoken && (until == null || fed < until * rate)) {
                    val i = audio.dequeueInputBuffer(10_000)
                    if (i >= 0) {
                        val b = audio.getInputBuffer(i)!!
                        val chunk = ByteArray(minOf(b.capacity(), 8192) / 4 * 4)
                        var n = 0
                        while (n < chunk.size) {
                            val r = pcm.read(chunk, n, chunk.size - n)
                            if (r < 0) break
                            n += r
                        }
                        b.clear()
                        b.put(chunk, 0, n)
                        spoken = n < chunk.size
                        audio.queueInputBuffer(i, 0, n, fed * 1_000_000 / rate, if (spoken) MediaCodec.BUFFER_FLAG_END_OF_STREAM else 0)
                        fed += n / 4
                    }
                    a.drain(false)
                }
            }
            var n = 0
            while (n < frames) {
                coroutineContext.ensureActive()
                val i = video.dequeueInputBuffer(10_000)
                if (i >= 0) {
                    val image = video.getInputImage(i) ?: throw Refused("This phone's video encoder can't take pictures.")
                    val (y, u, w) = image.planes
                    Native.open(Native.frame(n, width, height, y.buffer, y.rowStride, u.buffer, w.buffer, u.rowStride, u.pixelStride))
                    video.queueInputBuffer(i, 0, width * height * 3 / 2, n * 1_000_000L / fps, 0)
                    n++
                    sound(n.toDouble() / fps + 0.2)
                    progress(n.toFloat() / frames)
                }
                v.drain(false)
            }
            var closed = false
            while (!closed) {
                val i = video.dequeueInputBuffer(10_000)
                if (i >= 0) {
                    video.queueInputBuffer(i, 0, 0, frames * 1_000_000L / fps, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                    closed = true
                }
                v.drain(false)
            }
            sound(null)
        }
        v.drain(true)
        a.drain(true)
        v.flush()
        a.flush()
        file
    } finally {
        runCatching { video?.stop() }
        video?.release()
        runCatching { audio?.stop() }
        audio?.release()
        runCatching { mux?.muxer?.stop() }
        mux?.muxer?.release()
        Native.call("export.end".toByteArray(), "{}".toByteArray())
    }
}

/** Puts the film with the phone's videos. */
private suspend fun keep(app: Application, file: File, title: String): Uri = withContext(Dispatchers.IO) {
    val r = app.contentResolver
    val values = ContentValues().apply {
        put(MediaStore.Video.Media.DISPLAY_NAME, "$title.mp4")
        put(MediaStore.Video.Media.MIME_TYPE, "video/mp4")
        put(MediaStore.Video.Media.RELATIVE_PATH, "Movies/Roblox Creator")
        put(MediaStore.Video.Media.IS_PENDING, 1)
    }
    val uri = r.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, values) ?: throw Refused("The gallery refused the film.")
    r.openOutputStream(uri)!!.use { to -> file.inputStream().use { it.copyTo(to) } }
    r.update(uri, ContentValues().apply { put(MediaStore.Video.Media.IS_PENDING, 0) }, null, null)
    uri
}

@Composable
fun ExportSheet(s: Studio, onClose: () -> Unit) {
    val context = LocalContext.current
    val place = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { it?.let(s::savePlace) }
    val frame = s.frame
    var size by remember { mutableStateOf("${frame.resolution}") }
    var fps by remember { mutableStateOf("${frame.fps}") }
    val title = s.project?.text("title")?.ifEmpty { "Film" } ?: "Film"
    val done = s.exported
    Sheet({ if (s.exporting == null) onClose() }) {
        Heading("Export")
        val at = s.exporting
        when {
            at != null -> {
                Text(if (at == 0f) "Getting the film ready" else "Filming, ${(at * 100).toInt()}%")
                AppLinearProgressIndicator({ at }, Modifier.fillMaxWidth())
                Quiet("Long films take a while: every frame is drawn on this device. You can use other apps meanwhile; it goes on in the background.")
                OutlinedButton({ s.stopExport() }) { Text("Stop") }
            }
            done != null -> {
                Text(if (Build.VERSION.SDK_INT >= 29) "Saved in Movies/Roblox Creator." else "The film is ready. Share it to save it.")
                Button({
                    val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", done)
                    context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("video/mp4").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), null))
                }) { Text("Share") }
            }
            else -> {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Choice("Picture", size, (listOf(480, 720, 1080, 1440, 2160) + frame.resolution).distinct().sorted().map { "$it" to frame.pixels(it) }, { size = it }, Modifier.weight(1f))
                    Choice("Frames a second", fps, (listOf(24, 30, 60) + frame.fps).distinct().sorted().map { "$it" to "$it" }, { fps = it }, Modifier.weight(1f))
                }
                Button({ s.export(size.toInt(), fps.toInt(), title) }, Modifier.fillMaxWidth()) { Text("Make the video") }
                Quiet("Or take the whole film as a Roblox place, to go on in Rustudio or Roblox Studio.")
                OutlinedButton({ place.launch("$title.rbxl") }, Modifier.fillMaxWidth()) { Text("Save as a place file") }
            }
        }
    }
}

suspend fun keepFilm(app: Application, file: File, title: String) {
    if (Build.VERSION.SDK_INT >= 29) keep(app, file, title.replace(Regex("[\\\\/:*?\"<>|]"), " "))
}
