package io.github.anrandaniel2.robloxcreator

import android.app.Activity
import android.view.Surface
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import java.io.File
import java.nio.ByteBuffer

/** Something the Rust side refused, in words for the user. */
class Refused(message: String) : Exception(message)

/** The Rust library (rust/android). JSON in and out, as UTF-8. */
object Native {
    init {
        System.loadLibrary("robloxcreator")
    }

    @JvmStatic external fun start(activity: Activity, files: ByteArray, cache: ByteArray, resources: ByteArray): ByteArray
    @JvmStatic external fun call(op: ByteArray, args: ByteArray): ByteArray
    @JvmStatic external fun attach(surface: Surface, width: Int, height: Int): ByteArray
    @JvmStatic external fun detach(): ByteArray
    @JvmStatic external fun frame(
        n: Int, width: Int, height: Int,
        y: ByteBuffer, yRow: Int, u: ByteBuffer, v: ByteBuffer, uvRow: Int, uvStep: Int,
    ): ByteArray

    /** The other way round: Rust runs a command in the phone's shell. */
    @JvmStatic
    fun shell(command: ByteArray, seconds: Int): ByteArray =
        try { Phone.run(String(command), seconds) } catch (e: Exception) { obj("error" to (e.message ?: "$e")).toString() }.toByteArray()

    fun open(answer: ByteArray): Any? {
        val r = JSONObject(String(answer))
        if (r.has("error")) throw Refused(r.getString("error"))
        return r.opt("ok").takeUnless { it == JSONObject.NULL }
    }

    fun begin(activity: Activity) {
        val resources = File(activity.filesDir, "resources")
        val stamp = File(resources, ".for")
        val version = activity.packageManager.getPackageInfo(activity.packageName, 0).lastUpdateTime.toString()
        if (!stamp.exists() || stamp.readText() != version) {
            resources.mkdirs()
            for (name in activity.assets.list("resources").orEmpty()) {
                activity.assets.open("resources/$name").use { from -> File(resources, name).outputStream().use { from.copyTo(it) } }
            }
            stamp.writeText(version)
        }
        open(start(activity, activity.filesDir.path.toByteArray(), activity.cacheDir.path.toByteArray(), resources.path.toByteArray()))
    }
}

/** Calls the Rust side off the main thread. */
suspend fun api(op: String, args: JSONObject = JSONObject()): Any? =
    withContext(Dispatchers.IO) { Native.open(Native.call(op.toByteArray(), args.toString().toByteArray())) }

fun obj(vararg pairs: Pair<String, Any?>) = JSONObject().apply { pairs.forEach { (k, v) -> put(k, v ?: JSONObject.NULL) } }
fun arr(items: Iterable<Any?>) = JSONArray().apply { items.forEach { put(it) } }
fun JSONObject.copy() = JSONObject(toString())

fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }
fun JSONArray?.strings(): List<String> = if (this == null) emptyList() else (0 until length()).map { getString(it) }
fun JSONObject?.list(key: String): List<JSONObject> = this?.optJSONArray(key).objects()
fun JSONObject.array(key: String): JSONArray = optJSONArray(key) ?: JSONArray().also { put(key, it) }
fun JSONObject.text(key: String): String = if (isNull(key)) "" else optString(key)
fun JSONObject.number(key: String): Float = optDouble(key, 0.0).toFloat()

/** Text typed by the user as the JSON value it stands for, or itself. */
fun loose(s: String): Any = runCatching { JSONTokener(s).nextValue() }.getOrNull().takeIf { it is JSONArray } ?: s
