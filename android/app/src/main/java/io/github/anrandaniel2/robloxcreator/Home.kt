package io.github.anrandaniel2.robloxcreator

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONObject

@Composable
fun Home(s: Studio) {
    var naming by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf<JSONObject?>(null) }
    Box(Modifier.fillMaxSize()) {
        LazyColumn(contentPadding = PaddingValues(16.dp, 8.dp, 16.dp, 96.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (s.projects.isEmpty()) item { Quiet("No films yet. Start one with New film.") }
            items(s.projects, key = { it.text("id") }) { p ->
                Surface(Modifier.fillMaxWidth().clickable { s.openProject(p.text("id")) }, shape = RoundedCornerShape(12.dp), color = Ink.panel) {
                    Row(Modifier.padding(start = 16.dp, top = 12.dp, bottom = 12.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Heading(p.text("title"))
                            if (p.text("story").isNotEmpty()) Text(p.text("story"), maxLines = 2, overflow = TextOverflow.Ellipsis, color = Ink.quiet, style = MaterialTheme.typography.bodyMedium)
                            Spacer(Modifier.height(6.dp))
                            Quiet(if (p.optInt("scenes") == 0) "No scenes yet" else "${p.optInt("scenes")} scenes, ${clock(p.number("seconds"))}, ${p.optInt("characters")} characters")
                        }
                        IconButton({ deleting = p }) { Icon(Icons.Default.DeleteOutline, "Delete ${p.text("title")}", tint = Ink.quiet) }
                    }
                }
            }
        }
        ExtendedFloatingActionButton({ naming = true }, Modifier.align(Alignment.BottomEnd).padding(16.dp)) {
            Icon(Icons.Default.Add, null)
            Spacer(Modifier.width(8.dp))
            Text("New film")
        }
    }
    if (naming) {
        var title by remember { mutableStateOf("") }
        AlertDialog(
            { naming = false },
            title = { Text("New film") },
            text = { OutlinedTextField(title, { title = it }, label = { Text("Title") }, singleLine = true) },
            confirmButton = { TextButton({ naming = false; s.newProject(title) }) { Text("Create") } },
            dismissButton = { TextButton({ naming = false }) { Text("Cancel") } },
        )
    }
    deleting?.let { p ->
        AlertDialog(
            { deleting = null },
            title = { Text("Delete ${p.text("title")}?") },
            text = { Text("The film and the files imported into it are removed from this phone.") },
            confirmButton = { TextButton({ deleting = null; s.deleteProject(p.text("id")) }) { Text("Delete") } },
            dismissButton = { TextButton({ deleting = null }) { Text("Cancel") } },
        )
    }
}
