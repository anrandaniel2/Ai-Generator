package io.github.anrandaniel2.robloxcreator

import android.app.Activity
import android.app.Application
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import io.github.anrandaniel2.robloxcreator.aether.SubagentRun
import io.github.anrandaniel2.robloxcreator.aether.SubagentStatus
import io.github.anrandaniel2.robloxcreator.aether.TodoItem
import java.io.File
import kotlin.math.roundToInt

/** The film's shape, size and rate; the director chooses them, the user may too. */
class Frame(f: JSONObject?) {
    val aspect = f?.text("aspect")?.ifEmpty { null } ?: "16:9"
    val resolution = f?.optInt("resolution")?.takeIf { it > 0 } ?: 1080
    val fps = f?.optInt("fps")?.takeIf { it > 0 } ?: 30
    val ratio = aspect.split(":").mapNotNull { it.trim().toFloatOrNull() }.let { if (it.size == 2 && it[1] > 0) it[0] / it[1] else 16f / 9 }

    /** Width and height when the shorter side has `side` pixels. */
    fun size(side: Int): Pair<Int, Int> {
        fun even(v: Float) = (v / 2).roundToInt() * 2
        return if (ratio >= 1) even(side * ratio) to even(side.toFloat()) else even(side.toFloat()) to even(side / ratio)
    }

    fun pixels(side: Int) = size(side).let { "${it.first} × ${it.second}" }
    override fun toString() = "$aspect · ${resolution}p · $fps fps"
}

/** Home is the empty conversation a new film starts from. */
enum class Page { Home, Story, Live, Film, Cast, Animations, Settings }

/** What the screens show and do. The truth is on the Rust side. */
class Studio(app: Application) : AndroidViewModel(app) {
    val keys = Keys(app)

    var started by mutableStateOf(false)
        private set
    var fatal by mutableStateOf<String?>(null)
        private set
    var page by mutableStateOf(Page.Home)

    /** The part of the settings that is open; empty for the list. */
    var section by mutableStateOf("")

    /** What is being typed to the director. */
    private val drafts = mutableStateMapOf<String, String>()

    /** What is being written, kept for each film and for the next new one. */
    var draft: String
        get() = drafts[openId?.takeIf { project != null } ?: ""] ?: ""
        set(v) { drafts[openId?.takeIf { project != null } ?: ""] = v }
    var message by mutableStateOf<String?>(null)
    var busy by mutableStateOf<String?>(null)
        private set

    var projects by mutableStateOf<List<JSONObject>>(emptyList())
        private set
    var project by mutableStateOf<JSONObject?>(null)
        private set
    var openId by mutableStateOf<String?>(null)
        private set
    var timeline by mutableStateOf<JSONObject?>(null)
        private set
    var sceneIndex by mutableIntStateOf(0)
    var choices by mutableStateOf(JSONObject())
        private set
    var settings by mutableStateOf(JSONObject())
        private set
    var services by mutableStateOf<List<JSONObject>>(emptyList())
        private set

    var engine by mutableStateOf(JSONObject())
        private set
    var directing by mutableStateOf(false)
        private set
    var ask by mutableStateOf<JSONObject?>(null)
        private set
    val log = mutableStateListOf<JSONObject>()
    internal var helpers by mutableStateOf<List<SubagentRun>>(emptyList())
        private set
    var plan by mutableStateOf<List<TodoItem>>(emptyList())
        private set

    /** The live view's own state while it is open. */
    var live by mutableStateOf<JSONObject?>(null)
        private set

    /** The film the director is at work on, which need not be the one shown. */
    var atWork by mutableStateOf<String?>(null)
        private set

    /** What the engine has open: "film", an animation's key, or nothing. */
    var shown by mutableStateOf("")
        private set
    private var revision = 0
    private var shownRevision = -1
    var canUndo by mutableStateOf(false)
        private set
    var canRedo by mutableStateOf(false)
        private set

    /** Counts conversations, so an answer about the last one isn't taken for this one. */
    private var talk = 0
    /** The editor has the whole window; the conversation is put away. */
    var whole by mutableStateOf(false)

    /** Whether the app is on the screen. */
    var visible = false

    val scenes get() = project.list("scenes")
    val scene get() = scenes.getOrNull(sceneIndex)
    val compiled get() = timeline.list("scenes").firstOrNull { it.text("id") == scene?.text("id") }
    val stale get() = shown == "film" && shownRevision != revision
    val phase get() = engine.text("phase")
    val frame get() = Frame(project?.optJSONObject("frame"))
    val account: JSONObject get() = engine.optJSONObject("account") ?: JSONObject()

    fun start(activity: Activity) {
        viewModelScope.launch {
            try {
                withContext(Dispatchers.IO) { Native.begin(activity) }
                if (started) return@launch
                projects = (api("projects") as JSONArray).objects()
                choices = api("choices") as JSONObject
                loadSettings()
                started = true
                watch()
            } catch (e: Exception) {
                fatal = e.message ?: e.toString()
            }
        }
    }

    private suspend fun loadSettings() {
        val a = api("settings") as JSONObject
        settings = a.getJSONObject("settings")
        services = a.list("services")
    }

    private suspend fun watch() {
        var wasDirecting = false
        // Screens only draw again for what has changed.
        val last = HashMap<String, String>()
        fun news(key: String, v: Any?) = v.toString().let { last.put(key, it) != it }
        while (viewModelScope.isActive) {
            val at = talk
            val s = runCatching { api("state", obj("from" to if (project == null) Int.MAX_VALUE else log.size)) as JSONObject }.getOrNull()
            if (s != null && at == talk) {
                s.optJSONObject("engine").let { if (news("engine", it)) engine = it ?: JSONObject() }
                s.optJSONObject("live").let { if (news("live", it)) live = it }
                s.optJSONObject("ask").let { if (news("ask", it)) ask = it }
                if (news("helpers", s.optJSONArray("helpers"))) helpers = s.list("helpers").map(::helper)
                if (news("plan", s.optJSONArray("plan"))) plan = s.list("plan").map(::step)
                canUndo = s.optInt("undo") > 0
                canRedo = s.optInt("redo") > 0
                val lines = s.list("log")
                if (project != null) log.addAll(lines)
                directing = s.optBoolean("directing")
                if (!directing) atWork = null
                // Scenes appear as the director writes them, and changes made
                // by hand in the live view come back from there.
                val edited = news("edits", "${s.optInt("undo")} ${s.optInt("redo")}") && page == Page.Live
                if (project != null && (edited || directing && lines.isNotEmpty() || wasDirecting && !directing)) {
                    val title = project?.text("title")
                    runCatching { take(api("project") as JSONObject) }
                    if (project?.text("title") != title) runCatching { refreshProjects() }
                }
                if (wasDirecting && !directing) runCatching { refreshProjects() }
                if (wasDirecting && !directing && !visible) {
                    val end = log.lastOrNull { it.text("event") in listOf("done", "failed") }
                    val title = project?.text("title")?.ifEmpty { null } ?: "Your film"
                    if (end?.text("event") == "done") Work.tell(getApplication(), "$title is ready to watch", "The director has handed it over.")
                    else if (end != null && end.text("why") != "stopped") Work.tell(getApplication(), "The director stopped", end.text("why"))
                }
                wasDirecting = directing
                if (visible && under() != null) Work.begin(getApplication())
                signInCode()
            }
            delay(if (page in listOf(Page.Film, Page.Live) && phase == "ready") 60 else 250)
        }
    }

    private fun helper(h: JSONObject): SubagentRun {
        val state = when (h.text("state")) {
            "running" -> SubagentStatus.RUNNING
            "done" -> SubagentStatus.COMPLETED
            "failed" -> SubagentStatus.FAILED
            else -> SubagentStatus.STOPPED
        }
        val id = h.optInt("id")
        val steps = log.filter { it.optInt("agent") == id && it.text("event") == "calls" }.map { doing(it.text("tool"), it.optJSONObject("args")).second }
        return SubagentRun("$id", h.text("title"), h.text("task"), state, steps, if (state.active) h.text("now") else "", if (state.active) "" else h.text("now"))
    }

    private fun step(t: JSONObject) = TodoItem(
        t.text("text"),
        when (t.text("state")) { "done" -> TodoItem.Status.COMPLETED; "doing" -> TodoItem.Status.IN_PROGRESS; else -> TodoItem.Status.PENDING },
    )

    /** Runs something slow, showing `what` meanwhile and what went wrong after. */
    fun work(what: String? = null, body: suspend () -> Unit): Job = viewModelScope.launch {
        if (what != null) busy = what
        try {
            body()
        } catch (e: Refused) {
            message = e.message
        } finally {
            if (what != null) busy = null
        }
    }

    private var maps = ""

    private fun take(p: JSONObject) {
        project = p.getJSONObject("project")
        timeline = p.getJSONObject("timeline")
        // The film's own maps are among the sets to choose from.
        val now = project.list("maps").joinToString { "${it.text("id")} ${it.text("name")}" }
        if (now != maps) viewModelScope.launch { runCatching { choices = api("choices") as JSONObject; maps = now } }
        sceneIndex = sceneIndex.coerceIn(0, (scenes.size - 1).coerceAtLeast(0))
        revision++
    }

    suspend fun refreshProjects() {
        projects = (api("projects") as JSONArray).objects()
    }

    private suspend fun open(id: String) {
        val p = api("project.open", obj("id" to id)) as JSONObject
        talk++
        log.clear()
        if (openId != id) {
            leaveFilm()
            sceneIndex = 0
        }
        openId = id
        take(p)
    }

    fun openProject(id: String) = work {
        if (openId != id || project == null) open(id)
        page = Page.Story
    }

    fun deleteProject(id: String) = work {
        api("project.delete", obj("id" to id))
        if (openId == id) home()
        refreshProjects()
    }

    /** An empty page for the next film. */
    fun home() {
        leaveFilm()
        talk++
        log.clear()
        project = null
        timeline = null
        openId = null
        page = Page.Home
        work { refreshProjects() }
    }

    /** Back from wherever this is: a part of the settings, the settings, a page beside the story. */
    fun back() {
        if (page == Page.Settings && section.isNotEmpty()) section = ""
        else page = if (project == null) Page.Home else Page.Story
    }

    fun settings(at: String = "") {
        section = at
        page = Page.Settings
    }

    private val turns = Mutex()

    /** The live view: the film as it is being made. */
    suspend fun watchLive(on: Boolean) = turns.withLock {
        if (on) {
            shown = ""
            runCatching { api("live.open") }.onFailure { message = it.message }
        } else {
            runCatching { api("live.close"); api("play", obj("on" to false)) }
            live = null
        }
    }

    fun leaveFilm() {
        if (shown.isNotEmpty()) work { api("engine.close") }
        shown = ""
    }

    /** Plays an effect that isn't in the film yet, in place of the live view. */
    suspend fun tryVfx(which: JSONObject): JSONObject = turns.withLock {
        shown = ""
        val v = api("vfx.open", which) as JSONObject
        api("play", obj("on" to true))
        v
    }

    // Editing ---------------------------------------------------------------

    fun edit(change: (JSONObject) -> Unit) {
        val before = project ?: return
        val next = before.copy().also(change)
        project = next
        // What it was before goes along: the director may be changing the
        // same film, and only what was changed here is changed there.
        saving = work { take(api("project.put", obj("project" to next, "base" to before)) as JSONObject) }
    }

    private var saving: Job? = null

    /** Records the lines that were just changed, where their speaker has a voice. */
    fun speak(scene: String) = work {
        saving?.join()
        if ((timeline?.optInt("unspoken") ?: 0) > 0 && keyOf("nvidia").isNotEmpty()) tool("record_voices", obj("scene" to scene), "Recording the voice")
    }

    fun editScene(change: (JSONObject) -> Unit) = edit { p -> p.list("scenes").getOrNull(sceneIndex)?.let(change) }

    fun undo() = work { take(api("undo") as JSONObject) }
    fun redo() = work { take(api("redo") as JSONObject) }

    /** One of the director's own tools, used by hand. */
    fun tool(name: String, args: JSONObject, what: String? = null) = work(what) { use(name, args) }

    /** The same, for its answer. */
    suspend fun use(name: String, args: JSONObject): JSONObject {
        val r = api("tool", obj("name" to name, "args" to args, "keys" to allKeys()))
        take(api("project") as JSONObject)
        return r as? JSONObject ?: JSONObject()
    }

    // The engine ------------------------------------------------------------

    /** Opens the film if it isn't, or has changed; then goes on at `at`. */
    fun play(on: Boolean, at: Float? = null) = work {
        if (shown != "film" || stale) {
            val was = at ?: if (shown == "film") engine.number("time") else scenes.take(sceneIndex).sumOf { it.optDouble("duration") }.toFloat()
            busy = "Building the set"
            shown = "film"
            val r = revision
            try {
                api("film.open")
                shownRevision = r
            } catch (e: Refused) {
                shown = ""
                throw e
            } finally {
                busy = null
            }
            api("play", obj("on" to false))
            api("seek", obj("time" to was))
        } else if (at != null) {
            api("seek", obj("time" to at))
        }
        api("play", obj("on" to on))
    }

    fun resume() = work { api("play", obj("on" to true)) }

    fun pause() = work { api("play", obj("on" to false)) }

    fun seek(t: Float) = work { if (shown == "film") api("seek", obj("time" to t)) }

    fun preview(id: Long, rig: String, speed: Float, loop: Boolean) = work("Loading the animation") {
        shown = "$id $rig $loop"
        api("clip.open", obj("id" to id, "rig" to rig, "speed" to speed, "loop" to loop))
        api("play", obj("on" to true))
    }

    /** Shows a character on their own, standing. */
    fun look(idle: Long, rig: String, avatar: JSONObject, look: JSONObject?) = work("Dressing") {
        shown = "look $rig $avatar $look"
        api("clip.open", obj("id" to idle, "rig" to rig, "speed" to 1, "loop" to true, "avatar" to avatar, "look" to look))
        api("play", obj("on" to true))
    }

    // Director --------------------------------------------------------------

    /** The key kept for a service. */
    fun keyOf(service: String) = keys["key:$service"]

    /** Every key by whose it is: Rust keeps none of them. */
    fun allKeys() = JSONObject().also { all ->
        services.forEach { all.put(it.text("id"), keyOf(it.text("id"))) }
        choices.list("searches").forEach { "search:${it.text("id")}".let { k -> all.put(k, keys[k]) } }
    }

    fun direct(story: String) = work {
        val service = services.firstOrNull { it.text("id") == settings.text("provider") } ?: JSONObject()
        if (keyOf(service.text("id")).isEmpty() && !service.text("url").startsWith("http://")) {
            message = "Add your ${service.text("name")} API key first."
            settings("ai")
            return@work
        }
        if (project == null) {
            val id = (api("project.new", obj("title" to "")) as JSONObject).getString("id")
            refreshProjects()
            open(id)
            draft = story
            page = Page.Story
        }
        api("direct", obj("story" to story, "keys" to allKeys(), "mcp_token" to keys["mcp"], "phone" to (Phone.state == Phone.State.Ready)))
        draft = ""
        drafts.remove("")
        atWork = openId
        directing = true
    }

    fun stopHelper(id: String) = work { api("helper.stop", obj("id" to id.toInt())) }

    fun stopDirecting() = work {
        api("direct.stop")
        withContext(Dispatchers.IO) { Phone.stop() }
    }

    /** What goes on that should outlive the screen; for the notification. */
    fun under(): Under? {
        val title = project?.text("title")?.ifEmpty { null } ?: "Your film"
        val at = exporting
        return when {
            at != null -> Under("Making the video", "$title · ${(at * 100).toInt()}%", at)
            directing -> {
                val step = log.lastOrNull { it.text("event") == "calls" }
                val now = step?.let { doing(it.text("tool"), it.optJSONObject("args")).second } ?: "Reading the story"
                val all = plan.size.takeIf { it > 0 }
                val a = ask
                Under(
                    if (all == null) "Directing" else "Directing · ${plan.count { it.status == TodoItem.Status.COMPLETED }} of $all", now,
                    all?.let { plan.count { t -> t.status == TodoItem.Status.COMPLETED }.toFloat() / it }?.takeIf { it > 0 },
                    a?.let { q -> doing(q.text("tool"), q.optJSONObject("args")).second + (q.optJSONObject("args")?.let { x -> x.text("command").ifEmpty { x.text("code") } }?.ifEmpty { null }?.let { "\n$it" } ?: "") },
                )
            }
            account.text("code").isNotEmpty() -> Under("Signing in to Roblox", "Confirm ${account.text("code")} in the Roblox app, then come back")
            else -> null
        }
    }

    /** Ends everything `under` tells about. */
    fun stopAll() {
        if (exporting != null) stopExport()
        if (directing) stopDirecting()
        if (account.text("code").isNotEmpty()) work { api("sign_in.cancel") }
    }

    fun answer(allow: Boolean) = work { ask = null; api("direct.answer", obj("allow" to allow)) }

    fun saveSettings(s: JSONObject) = work {
        val was = settings
        settings = s
        try {
            api("settings.put", obj("settings" to s))
            loadSettings()
        } catch (e: Refused) {
            settings = was
            throw e
        }
    }

    fun change(f: (JSONObject) -> Unit) = saveSettings(settings.copy().also(f))

    // Roblox account --------------------------------------------------------

    /** Waiting for the code, to open Roblox's app with it. */
    private var signing = false

    fun signIn() = work {
        signing = true
        api("sign_in")
    }

    private var waited = false

    private fun signInCode() {
        if (waited && account.optBoolean("signed_in")) {
            message = "Signed in to Roblox as ${account.text("name")}."
            if (!visible) Work.tell(getApplication(), "Signed in to Roblox", "As ${account.text("name")}. You can go back to Roblox Creator.")
        }
        waited = account.text("code").isNotEmpty()
        if (signing && account.text("link").isNotEmpty()) {
            signing = false
            openRoblox()
        }
    }

    /** Roblox's own app, at its page for the code that is being waited for. */
    fun openRoblox() {
        val app = getApplication<Application>()
        fun go(url: String) = runCatching { app.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.isSuccess
        if (account.text("link").isNotEmpty() && !go(account.text("link"))) {
            noRoblox = true
        }
    }

    /** Roblox's app isn't on this device. */
    var noRoblox by mutableStateOf(false)

    // Files -----------------------------------------------------------------

    /** Copies a picked file where Rust can read it. */
    suspend fun fetch(uri: Uri): Pair<File, String> = withContext(Dispatchers.IO) {
        val r = getApplication<Application>().contentResolver
        val name = r.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file.rbxm"
        val to = File(getApplication<Application>().cacheDir, "picked")
        (r.openInputStream(uri) ?: throw Refused("That file can't be opened.")).use { from -> to.outputStream().use { from.copyTo(it) } }
        to to name
    }

    fun importModel(uri: Uri) = work("Importing") {
        val (file, name) = fetch(uri)
        val m = api("project.import", obj("path" to file.path, "name" to name)) as JSONObject
        take(api("project") as JSONObject)
        message = if (m.optBoolean("environment")) "${m.text("name")} can now be a scene's environment." else "${m.text("name")} can now be placed as a prop."
    }

    var exporting by mutableStateOf<Float?>(null)
        private set
    var exportOpen by mutableStateOf(false)
    var pictureOpen by mutableStateOf(false)
    var exported by mutableStateOf<File?>(null)
        private set
    private var exportJob: Job? = null

    fun export(resolution: Int, fps: Int, title: String) {
        exported = null
        exporting = 0f
        shown = ""
        exportJob = work {
            try {
                val f = export(getApplication(), resolution, fps) { exporting = it }
                keepFilm(getApplication(), f, title)
                exported = f
                if (!visible) Work.tell(getApplication(), "The video is ready", "$title is in Movies/Roblox Creator.")
            } catch (e: IllegalStateException) {
                // (what a codec throws, a CancellationException aside)
                if (e is kotlinx.coroutines.CancellationException) throw e
                message = "This device's encoder stopped: ${e.message}. A smaller picture may work."
            } finally {
                exporting = null
            }
        }
    }

    fun stopExport() = exportJob?.cancel()

    fun savePlace(uri: Uri) = work("Saving the place") {
        val f = File(getApplication<Application>().cacheDir, "film.rbxl")
        api("project.place", obj("path" to f.path))
        withContext(Dispatchers.IO) { getApplication<Application>().contentResolver.openOutputStream(uri)!!.use { to -> f.inputStream().use { it.copyTo(to) } } }
        message = "Place saved. It opens in Rustudio or Roblox Studio."
    }
}
