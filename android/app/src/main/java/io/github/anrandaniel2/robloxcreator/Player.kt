package io.github.anrandaniel2.robloxcreator

import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.viewinterop.AndroidView
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** One window at a time shows the engine; its thread hands them over in order. */
private val windows = Executors.newSingleThreadExecutor()

/** The engine's picture. `size` is what it draws; the phone scales it. */
@Composable
fun EngineView(s: Studio, width: Int, height: Int, modifier: Modifier, overlay: @Composable BoxScope.() -> Unit = {}) {
    Box(modifier.background(Color.Black), Alignment.Center) {
        if (s.phase !in listOf("", "starting", "installing", "failed")) key(width, height) { AndroidView({ context ->
            SurfaceView(context).apply {
                holder.setFixedSize(width, height)
                holder.addCallback(object : SurfaceHolder.Callback {
                    override fun surfaceCreated(h: SurfaceHolder) = Unit
                    override fun surfaceChanged(h: SurfaceHolder, format: Int, w: Int, hh: Int) {
                        windows.execute {
                            runCatching { if (h.surface.isValid) Native.open(Native.attach(h.surface, w, hh)) }
                                .onFailure { e -> post { s.message = "The picture can't be shown: ${e.message}" } }
                        }
                    }
                    // Android takes the surface back when this returns.
                    override fun surfaceDestroyed(h: SurfaceHolder) {
                        runCatching { windows.submit { Native.detach() }.get(3, TimeUnit.SECONDS) }
                    }
                })
            }
        }, Modifier.fillMaxSize()) }
        overlay()
    }
}
