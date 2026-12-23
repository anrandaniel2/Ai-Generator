package io.github.anrandaniel2.robloxcreator

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import org.json.JSONObject

@Composable
fun Story(s: Studio) {
    var story by remember(s.project?.text("title")) { mutableStateOf(s.project?.text("story") ?: "") }
    val list = rememberLazyListState()
    LaunchedEffect(s.log.size) { if (s.log.isNotEmpty()) list.animateScrollToItem(s.log.size) }
    LazyColumn(Modifier.fillMaxSize().imePadding(), list, PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item {
            OutlinedTextField(
                story, { story = it }, Modifier.fillMaxWidth().onFocusLost { if (!s.directing && story != s.project?.text("story")) s.edit { it.put("story", story) } }, minLines = 6, enabled = !s.directing,
                label = { Text("Your story") },
                placeholder = { Text("The boy enters the classroom, everyone laughs at him, and he slowly walks toward an empty seat.") },
            )
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (s.directing) OutlinedButton({ s.stopDirecting() }) { Text("Stop") }
                else Button({ s.direct(story) }, enabled = story.isNotBlank()) {
                    Icon(Icons.Default.Videocam, null)
                    Spacer(Modifier.width(8.dp))
                    Text(if (s.scenes.isEmpty()) "Make the film" else "Direct again")
                }
                Spacer(Modifier.width(12.dp))
                if (s.directing) CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                else if (s.scenes.isNotEmpty()) TextButton({ s.page = Page.Film }) { Text("Watch it") }
            }
            if (s.log.isEmpty() && s.scenes.isEmpty()) {
                Spacer(Modifier.height(12.dp))
                Quiet("NVIDIA NIM reads your story, casts the characters, picks animations from Roblox that fit each moment, and films it on the sets. You can change everything afterwards.")
            }
        }
        itemsIndexed(s.log) { _, e -> Step(e) }
    }
}

/** What a tool does, in the director's voice. */
private fun doing(tool: String, a: JSONObject?): String = when (tool) {
    "list_environments" -> "Looks at the sets"
    "list_sounds" -> "Listens through the sounds"
    "list_wardrobe" -> "Goes through the wardrobe"
    "search_animations" -> "Searches animations for \"${a?.text("query")}\""
    "find_animations_online" -> "Searches Roblox for \"${a?.text("query")}\""
    "search_assets" -> "Searches Roblox models for \"${a?.text("query")}\""
    "import_model" -> "Imports model ${a?.text("asset_id")}"
    "create_character" -> "Casts ${a?.text("name")}"
    "write_scene" -> "Writes the scene ${a?.text("title")?.ifEmpty { a.text("id") }}"
    "apply_animation" -> "Animates ${a?.text("character")}"
    "move_character" -> "Moves ${a?.text("character")}"
    "capture_preview" -> "Looks at a frame of ${a?.text("scene")}"
    "run_luau" -> "Wants to run a script"
    "check" -> "Checks the film"
    "finish" -> "Hands the film over"
    else -> tool.removePrefix("rustudio_").replace('_', ' ').replaceFirstChar { it.uppercase() }
}

@Composable
private fun Step(e: JSONObject) {
    when (e.text("event")) {
        "says" -> Text(e.text("text"))
        "calls" -> Quiet(doing(e.text("tool"), e.optJSONObject("args")))
        "answered" -> if (!e.optBoolean("ok")) Text(e.text("text"), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
        "waiting" -> Quiet(e.text("why"))
        "failed" -> Text(e.text("why"), color = MaterialTheme.colorScheme.error)
        "done" -> {
            val problems = e.optJSONArray("problems").strings()
            if (problems.isEmpty()) Heading("The film is ready to watch.")
            else Text("Still to fix:\n" + problems.joinToString("\n"), color = MaterialTheme.colorScheme.error)
        }
    }
}
