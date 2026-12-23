package io.github.anrandaniel2.robloxcreator

import android.content.Context
import android.system.Os
import android.system.OsConstants
import androidx.annotation.Keep
import org.json.JSONObject
import java.io.IOException
import java.io.InputStream
import java.util.Collections
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.system.exitProcess

/**
 * Runs shell commands in Shizuku's process, never in the app's own. After
 * Aether's `AetherUserService` (MIT, see third_party/aether). Shizuku makes it
 * by name with either constructor.
 */
@Keep
class PhoneService() : IPhone.Stub() {
    @Keep
    constructor(@Suppress("UNUSED_PARAMETER") context: Context?) : this()

    private val running = Collections.synchronizedSet(HashSet<Process>())

    /** Reads to the end but keeps only the first `most` characters. */
    private class Pipe(from: InputStream, private val most: Int) {
        private val text = StringBuilder()
        private var lost = 0
        private val reader = thread(isDaemon = true) {
            try {
                val part = CharArray(8192)
                from.reader().use { r ->
                    while (true) {
                        val n = r.read(part)
                        if (n < 0) break
                        synchronized(text) {
                            val keep = minOf(n, most - text.length)
                            text.append(part, 0, keep)
                            lost += n - keep
                        }
                    }
                }
            } catch (_: IOException) {
                // (it was stopped)
            }
        }

        fun read(): String {
            reader.join(2000)
            return synchronized(text) { if (lost > 0) "$text\n… $lost more characters" else text.toString() }
        }
    }

    override fun run(command: String, seconds: Int): String {
        val p = try {
            // In a session of its own, so everything it starts can be ended with it.
            ProcessBuilder("/system/bin/setsid", "sh", "-c", command).start()
        } catch (e: IOException) {
            return JSONObject().put("error", "the command could not be started: ${e.message}").toString()
        }
        running += p
        try {
            p.outputStream.close()
            val out = Pipe(p.inputStream, 60_000)
            val errors = Pipe(p.errorStream, 20_000)
            val ended = p.waitFor(seconds.toLong(), TimeUnit.SECONDS)
            if (!ended) kill(p)
            return JSONObject()
                .put("exit", if (ended) p.exitValue() else JSONObject.NULL)
                .put("output", out.read())
                .put("errors", errors.read())
                .apply { if (!ended) put("stopped", "it ran longer than $seconds s") }
                .toString()
        } finally {
            running -= p
        }
    }

    private fun kill(p: Process) {
        Regex("pid=(\\d+)").find(p.toString())?.groupValues?.get(1)?.toIntOrNull()?.let { runCatching { Os.kill(-it, OsConstants.SIGKILL) } }
        p.destroyForcibly()
    }

    override fun stop() = synchronized(running) { running.forEach(::kill) }

    override fun destroy() {
        stop()
        exitProcess(0)
    }
}
