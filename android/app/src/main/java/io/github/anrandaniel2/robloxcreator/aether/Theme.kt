// From Aether (https://github.com/aether-aiagent/aether), Copyright (c) 2026 Sanuu7, MIT License: see third_party/aether.
// Changed for Roblox Creator: package, resources, and what tied it to Aether's own data.
package io.github.anrandaniel2.robloxcreator.aether

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalContext

val LocalProgressBarStyle = staticCompositionLocalOf { ProgressBarStyle.SQUIGGLY }

/** Avoid expensive decoration on low-memory devices and in battery-saver mode. */
internal val LocalLiteEffects = staticCompositionLocalOf { false }

/**
 * Material You dynamic color on Android 12+ when asked for, else one of the tonal
 * palettes, with Google Sans Flex. True black keeps the accents and blacks out the
 * surfaces. The scheme app-wide is the calm one; controls opt into the expressive one.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun AetherTheme(
    themeMode: ThemeMode = ThemeMode.SYSTEM,
    dynamicColor: Boolean = false,
    progressBarStyle: ProgressBarStyle = ProgressBarStyle.SQUIGGLY,
    colorPalette: ThemePalette = ThemePalette.BLUE,
    content: @Composable () -> Unit,
) {
    val dark = when (themeMode) {
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK, ThemeMode.AMOLED -> true
    }
    val context = LocalContext.current
    val liteEffects = remember(context) {
        val activity = context.getSystemService(android.app.ActivityManager::class.java)
        val power = context.getSystemService(android.os.PowerManager::class.java)
        activity?.isLowRamDevice == true || power?.isPowerSaveMode == true
    }
    val base = when {
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
            if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        else -> colorPalette.colorScheme(dark)
    }
    CompositionLocalProvider(
        LocalLiteEffects provides liteEffects,
        LocalStatusColors provides (if (dark) StatusDark else StatusLight),
        LocalProgressBarStyle provides progressBarStyle,
    ) {
        MaterialTheme(
            colorScheme = if (themeMode == ThemeMode.AMOLED) base.amoledSurfaces() else base,
            typography = AetherTypography,
            shapes = AetherShapes,
            motionScheme = MotionScheme.standard(),
            content = content,
        )
    }
}
