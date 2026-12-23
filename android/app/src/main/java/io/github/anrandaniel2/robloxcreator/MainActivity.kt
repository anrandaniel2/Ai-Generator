package io.github.anrandaniel2.robloxcreator

import android.app.ActivityManager
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.graphics.luminance
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.launch
import java.io.File

class MainActivity : ComponentActivity() {
    private val studio: Studio by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        studio.start(this)
        setContent {
            // The screen stays on while something is being made or shown.
            val on = studio.exporting != null || studio.directing || studio.engine.optBoolean("playing")
            LaunchedEffect(on) { if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }
            CreatorTheme(studio.settings.optJSONObject("look")) {
                val light = MaterialTheme.colorScheme.surface.luminance() > 0.5f
                LaunchedEffect(light) {
                    val bars = if (light) SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT) else SystemBarStyle.dark(Color.TRANSPARENT)
                    enableEdgeToEdge(bars, bars)
                }
                App(studio)
            }
        }
    }

    override fun onStart() {
        super.onStart()
        if (studio.live != null) studio.resume()
    }

    override fun onStop() {
        super.onStop()
        if (studio.shown == "film" || studio.live != null) studio.pause()
    }

    // Rustudio's engine asks its activity these by name (android_ffi.rs).
    // The answers that belong to its own editor are empty here.

    private val memory get() = ActivityManager.MemoryInfo().also { getSystemService(ActivityManager::class.java).getMemoryInfo(it) }

    fun getAvailableMemoryMb(): Int = (memory.availMem shr 20).toInt()
    fun isLowMemory(): Boolean = memory.lowMemory
    fun getSmallestScreenWidthDp(): Float = resources.configuration.smallestScreenWidthDp.toFloat()
    fun getPrimaryAbi(): String = Build.SUPPORTED_ABIS.first()
    fun getDeviceModelTag(): String = Build.MODEL
    fun getDeviceInfo(): String = "${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}"
    fun isChromeOs(): Boolean = packageManager.hasSystemFeature("org.chromium.arc")
    fun getThermalHeadroom(seconds: Int): Float = if (Build.VERSION.SDK_INT >= 30) getSystemService(PowerManager::class.java).getThermalHeadroom(seconds) else Float.NaN
    fun getAppVersionCode(): Long = packageManager.getPackageInfo(packageName, 0).longVersionCode
    fun getExternalLogsDir(): String = File(filesDir, "logs").apply { mkdirs() }.path
    fun openUrl(url: String) {
        if (url.startsWith("https://")) runOnUiThread { runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } }
    }

    fun getSafeInsetsDp(): FloatArray = FloatArray(4)
    fun getImeHeightDp(): Float = 0f
    fun hasHardwareKeyboard(): Boolean = false
    fun showKeyboard() = Unit
    fun hideKeyboard() = Unit
    fun resetImeComposition() = Unit
    fun setKeyboardAutocorrect(on: Boolean) = Unit
    fun takeImeEvents(): String? = null
    fun setPointerCapture(on: Boolean) = Unit
    fun setOrientationMode(mode: Int) = Unit
    fun performHaptic(kind: Int) = Unit
    fun clipboardSet(text: String) = Unit
    fun clipboardGet(): String? = null
    fun shareText(title: String, text: String): Boolean = false
    fun runFileDialog(kind: Int, title: String?, name: String?, filter: String?): String? = null
    fun showAlert(title: String?, text: String?) {
        studio.viewModelScope.launch { studio.message = text ?: title }
    }
    fun takePendingOpenPath(): String? = null
    fun isTestLoop(): Boolean = false
    fun getTestLoopScenario(): Int = 0
    fun finishCleanly() = Unit
    fun canInstallPackages(): Boolean = false
    fun installApk(path: String): String? = "not in this app"
    fun openLocalPath(path: String): String? = "not in this app"
    fun saveScreenshotToGallery(path: String): String? = "not in this app"
}
