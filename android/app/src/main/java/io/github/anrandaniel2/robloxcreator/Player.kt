package io.github.anrandaniel2.robloxcreator

import android.util.Log
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.viewinterop.AndroidView
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** One window at a time shows the engine; its thread hands them over in order. */
private val windows = Executors.newSingleThreadExecutor()

/** The surface that is to have the picture. */
@Volatile private var wanted: SurfaceHolder? = null

/** Gives the engine a surface, again when it isn't free yet. */
private fun give(h: SurfaceHolder, w: Int, hh: Int): String? {
    var why: Throwable? = null
    repeat(20) {
        if (wanted !== h) return null
        why = runCatching {
            if (h.surface.isValid) Native.open(Native.attach(h.surface, w, hh)) else error("the surface isn't there yet")
        }.exceptionOrNull() ?: return null.also { Log.i("Reel", "a picture of ${w}x$hh") }
        Log.w("Reel", "no picture of ${w}x$hh: ${why?.message}")
        Thread.sleep(250)
    }
    return why?.message
}

/**
 * The engine's picture. `size` is what it draws; the phone scales it. A new
 * size changes the same surface: a view that is replaced leaves a gap in
 * which the main thread waits for the engine.
 */
@Composable
fun EngineView(s: Studio, width: Int, height: Int, modifier: Modifier, overlay: @Composable BoxScope.() -> Unit = {}) {
    Box(modifier.background(Color.Black), Alignment.Center) {
        if (s.phase !in listOf("", "starting", "installing", "failed")) AndroidView({ context ->
            SurfaceView(context).apply {
                Log.i("Reel", "a view for the picture, ${s.phase}")
                holder.setFixedSize(width, height)
                holder.addCallback(object : SurfaceHolder.Callback {
                    override fun surfaceCreated(h: SurfaceHolder) = Unit
                    override fun surfaceChanged(h: SurfaceHolder, format: Int, w: Int, hh: Int) {
                        wanted = h
                        windows.execute { give(h, w, hh)?.let { why -> post { s.message = "The picture can't be shown: $why" } } }
                    }
                    // Android takes the surface back when this returns.
                    override fun surfaceDestroyed(h: SurfaceHolder) {
                        Log.i("Reel", "the picture's surface goes, ${s.phase}")
                        // (the next one may have taken its place already)
                        if (wanted === h) wanted = null
                        runCatching { windows.submit { if (wanted == null) Native.detach() }.get(3, TimeUnit.SECONDS) }
                    }
                })
            }
        }, Modifier.fillMaxSize(), update = { it.holder.setFixedSize(width, height) })
        overlay()
    }
}
