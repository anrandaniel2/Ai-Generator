package io.github.anrandaniel2.robloxcreator

import android.media.MediaPlayer
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.PlayArrow
import androidx.compose.material.icons.outlined.Stop
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveIconButton
import io.github.anrandaniel2.robloxcreator.aether.OutlinedButton
import io.github.anrandaniel2.robloxcreator.aether.SettingsChoiceGroup
import io.github.anrandaniel2.robloxcreator.aether.SpinningCookie
import io.github.anrandaniel2.robloxcreator.aether.TextButton
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject

/** Plays one thing at a time, to hear it before it is chosen. */
private class Ear(private val s: Studio) {
    private var player: MediaPlayer? = null
    private var turn = 0

    /** What is being fetched or heard. */
    var on by mutableStateOf<String?>(null)
        private set
    var loading by mutableStateOf(false)
        private set

    fun hear(key: String, file: suspend () -> String) {
        val same = on == key
        stop()
        if (same) return
        val mine = ++turn
        on = key
        loading = true
        s.work {
            try {
                val path = file()
                if (mine != turn) return@work
                player = MediaPlayer().apply {
                    setDataSource(path)
                    setOnCompletionListener { if (mine == turn) stop() }
                    prepare()
                    start()
                }
            } catch (e: java.io.IOException) {
                s.message = "This device can't play that one: ${e.message}"
                if (mine == turn) stop()
            } catch (e: Refused) {
                if (mine == turn) stop()
                throw e
            } finally {
                if (mine == turn) loading = false
            }
        }
    }

    fun stop() {
        turn++
        player?.release()
        player = null
        on = null
        loading = false
    }
}

@Composable
private fun ear(s: Studio): Ear {
    val ear = remember { Ear(s) }
    DisposableEffect(Unit) { onDispose { ear.stop() } }
    return ear
}

@Composable
private fun Hear(ear: Ear, key: String, name: String, file: suspend () -> String) = ExpressiveIconButton({ ear.hear(key, file) }) {
    if (ear.on == key && ear.loading) SpinningCookie(MaterialTheme.colorScheme.primary, size = 18.dp)
    else if (ear.on == key) Icon(Icons.Outlined.Stop, "Stop", Modifier.size(22.dp), tint = MaterialTheme.colorScheme.primary)
    else Icon(Icons.Outlined.PlayArrow, "Listen to $name", Modifier.size(22.dp))
}

/** The chosen sound, and a search through all of them to change it. */
@Composable
fun SoundPicker(s: Studio, key: String, onPick: (String) -> Unit) {
    val ear = ear(s)
    var searching by remember { mutableStateOf(false) }
    var text by remember { mutableStateOf("") }
    var kind by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    val own = s.choices.list("sounds")
    var name by remember { mutableStateOf(own.firstOrNull { it.text("key") == key }?.text("name") ?: s.timeline?.optJSONObject("names")?.text(key)?.ifEmpty { null } ?: key) }
    suspend fun file(k: String) = api("sounds.file", obj("key" to k)) as String

    if (!searching) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(name, Modifier.weight(1f))
            Hear(ear, key, name) { file(key) }
            TextButton({ searching = true }) { Text("Change") }
        }
        return
    }
    LaunchedEffect(text, kind) {
        delay(200)
        found = runCatching { (api("sounds", obj("text" to text, "kind" to kind)) as JSONArray).objects() }.getOrDefault(emptyList())
    }
    Search(text, { text = it }, "Search ${s.choices.optInt("tunes") + own.size} sounds and songs")
    SettingsChoiceGroup(listOf("" to "All", "music" to "Music", "effect" to "Effects", "ambience" to "Ambience"), { it == kind }, { kind = it })
    val near = own.filter { o -> (kind.isEmpty() || o.text("kind") == kind) && text.isNotBlank() && text.trim().split(' ').all { "${o.text("name")} ${o.text("key")}".contains(it, true) } }
    Column {
        (near + found).take(24).forEach { t ->
            val k = t.text("key")
            val title = t.text("title").ifEmpty { t.text("name") }
            Row(Modifier.fillMaxWidth().clickable { ear.stop(); name = title; onPick(k); searching = false }.padding(vertical = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Quiet(listOf(t.text("kind"), if (t.has("seconds")) secs(t.number("seconds")) else "", t.text("author")).filter { it.isNotEmpty() }.joinToString(", "))
                }
                Hear(ear, k, title) { file(k) }
            }
        }
        if (found.isEmpty() && near.isEmpty() && text.isNotBlank()) Quiet("Nothing by that name. Other words may find it: a mood, a thing, or what makes the noise.")
    }
}

/** Who speaks for a character (or the narrator), how high, and a way to hear it. */
@Composable
fun VoicePicker(s: Studio, who: String, name: String, voice: String, pitch: Float) {
    if (s.keyOf("nvidia").isEmpty()) {
        Quiet("With an NVIDIA API key, NVIDIA's text to speech can speak their lines.")
        TextButton({ s.settings("ai") }) { Text("Add a key") }
        return
    }
    val ear = ear(s)
    var language by remember { mutableStateOf(voice.substringBefore('.').ifEmpty { "EN-US" }) }
    var all by remember { mutableStateOf<JSONObject?>(null) }
    var why by remember { mutableStateOf("") }
    LaunchedEffect(language) {
        try {
            all = api("voices", obj("keys" to s.allKeys(), "language" to language)) as JSONObject
        } catch (e: Refused) {
            why = e.message ?: ""
        }
    }
    val a = all
    if (a == null) {
        if (why.isEmpty()) Quiet("Looking up the voices") else Quiet("The voices can't be listed right now: $why")
        return
    }
    fun cast(v: String, p: Float) = s.tool("cast_voice", obj("character" to who, "voice" to v, "pitch" to p), if (v.isEmpty()) null else "Recording the lines")
    val languages = a.optJSONArray("languages").strings()
    if (languages.size > 1) Choice("Language", language, languages.map { it to java.util.Locale.forLanguageTag(it).displayName }, { language = it }, Modifier.fillMaxWidth())
    val people = a.list("voices").map { v -> v.text("voice") to "${v.text("voice").substringAfter('.')}, ${v.text("who")}, ${v.text("about")}${if ((v.optJSONArray("tones")?.length() ?: 0) > 1) ", acts" else ""}" }
    Choice("Voice", voice, listOf("" to "None, only shown as text") + people.filter { it.first.startsWith(language.take(2)) || it.first == voice }, { cast(it, pitch) }, Modifier.fillMaxWidth())
    if (voice.isNotEmpty()) {
        var high by remember(pitch) { mutableFloatStateOf(pitch) }
        if (who != "narrator") {
            Text("Pitch ${(high * 100).toInt()}%")
            Slider(high, { high = it }, valueRange = 0.75f..1.3f, onValueChangeFinished = { cast(voice, (high * 100).toInt() / 100f) })
        }
        OutlinedButton({
            ear.hear("voice") { api("voices.try", obj("keys" to s.allKeys(), "voice" to voice, "pitch" to high, "text" to "Hello, I am $name. This is how I sound in your film.")) as String }
        }) { Text(if (ear.on != "voice") "Listen" else if (ear.loading) "Recording" else "Stop") }
    }
}
