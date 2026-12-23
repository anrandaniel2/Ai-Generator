package io.github.anrandaniel2.robloxcreator.aether

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.contentColorFor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow

// What Aether's components need from the parts of Aether that aren't here.

enum class ThemeMode { SYSTEM, LIGHT, DARK, AMOLED }
enum class ProgressBarStyle { FLAT, SQUIGGLY }

/** One helper of the director, as the floating deck shows it. */
internal data class SubagentRun(
    val id: String,
    val name: String,
    val prompt: String,
    val status: SubagentStatus,
    val steps: List<String> = emptyList(),
    val preview: String = "",
    val output: String = "",
)

internal enum class SubagentStatus(val active: Boolean) { QUEUED(true), RUNNING(true), COMPLETED(false), FAILED(false), STOPPED(false), INTERRUPTED(false) }

/** One line of the director's plan. */
data class TodoItem(val content: String, val status: Status = Status.PENDING) {
    enum class Status { PENDING, IN_PROGRESS, COMPLETED }
}

// Aether's glass is off in the app it ships; without it these are plain colour.

internal enum class AetherGlassMode { OFF, LIQUID }
internal data class AetherGlassStyle(val mode: AetherGlassMode = AetherGlassMode.OFF)

internal val LocalAetherGlass = staticCompositionLocalOf { AetherGlassStyle() }

internal fun Modifier.aetherGlass(color: Color, shape: Shape = RectangleShape): Modifier = background(color, shape)
internal fun Modifier.aetherGlassChrome(color: Color, shape: Shape): Modifier = background(color, shape)
internal fun Modifier.aetherGlassOverlay(shape: Shape): Modifier = background(Color.Transparent, shape)

@Composable
internal fun AetherGlassSurface(
    modifier: Modifier = Modifier,
    shape: Shape = RectangleShape,
    color: Color = MaterialTheme.colorScheme.surface,
    contentColor: Color = contentColorFor(color),
    border: BorderStroke? = null,
    content: @Composable () -> Unit,
) = Surface(modifier = modifier, shape = shape, color = color, contentColor = contentColor, border = border, content = content)

@Composable
internal fun AetherGlassSurface(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    shape: Shape = RectangleShape,
    color: Color = MaterialTheme.colorScheme.surface,
    contentColor: Color = contentColorFor(color),
    border: BorderStroke? = null,
    interactionSource: MutableInteractionSource? = null,
    content: @Composable () -> Unit,
) = Surface(onClick = onClick, modifier = modifier, enabled = enabled, shape = shape, color = color, contentColor = contentColor, border = border, interactionSource = interactionSource, content = content)

/** Text a light runs over while something works. From Aether's ChatActivity.kt. */
@Composable
internal fun ChatShimmerText(text: String, running: Boolean, modifier: Modifier = Modifier, style: TextStyle = MaterialTheme.typography.labelLarge) {
    val scheme = MaterialTheme.colorScheme
    if (!running) {
        Text(text, modifier, style = style, color = scheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        return
    }
    val x by rememberInfiniteTransition(label = "Chat activity").animateFloat(-180f, 650f, infiniteRepeatable(tween(1600, easing = LinearEasing), RepeatMode.Restart), label = "Chat text shimmer")
    Text(
        text, modifier,
        style = style.copy(brush = Brush.linearGradient(listOf(scheme.onSurfaceVariant, scheme.onSurface, scheme.onSurfaceVariant), start = Offset(x, 0f), end = Offset(x + 160f, 0f))),
        maxLines = 1, overflow = TextOverflow.Ellipsis,
    )
}
