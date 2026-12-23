package io.github.anrandaniel2.robloxcreator

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONArray
import org.json.JSONObject

private val Groups = listOf(
    "read" to "Look at the film and the library",
    "edit" to "Change the film",
    "network" to "Search and download from Roblox",
    "preview" to "Look at frames in the engine",
    "luau" to "Run scripts in the running film",
)

@Composable
fun SettingsPage(s: Studio) {
    val context = LocalContext.current
    fun browse(url: String) = runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
    fun change(f: (JSONObject) -> Unit) = s.saveSettings(s.settings.copy().also(f))
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 40.dp), Arrangement.spacedBy(12.dp)) {
        Heading("NVIDIA NIM", Modifier.padding(top = 8.dp))
        var key by remember { mutableStateOf(s.keys["nim"]) }
        OutlinedTextField(key, { key = it; s.keys["nim"] = it.trim() }, Modifier.fillMaxWidth(), label = { Text("API key") }, placeholder = { Text("nvapi-") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
        Quiet("Kept encrypted on this phone, and only sent to the address below.")
        TextButton({ browse("https://build.nvidia.com/settings/api-keys") }) { Text("Get a key from NVIDIA") }
        var models by remember { mutableStateOf<List<String>>(emptyList()) }
        var picking by remember { mutableStateOf(false) }
        var model by remember(s.settings.text("model")) { mutableStateOf(s.settings.text("model")) }
        OutlinedTextField(model, { model = it }, Modifier.fillMaxWidth().onFocusLost { if (model.isNotBlank() && model != s.settings.text("model")) change { it.put("model", model.trim()) } }, label = { Text("Model") }, singleLine = true)
        OutlinedButton({ s.work("Asking NVIDIA") { models = (api("models") as JSONArray).strings(); picking = true } }) { Text("Choose from NVIDIA's list") }
        Toggle("The model can see pictures", s.settings.optBoolean("vision"), { on -> change { it.put("vision", on) } }, "The director then checks its own shots.")
        var url by remember(s.settings.text("url")) { mutableStateOf(s.settings.text("url")) }
        OutlinedTextField(url, { url = it }, Modifier.fillMaxWidth().onFocusLost { if (url != s.settings.text("url")) change { it.put("url", url.trim()) } }, label = { Text("Address") }, singleLine = true)

        HorizontalDivider()
        Heading("Roblox account")
        val a = s.account
        when {
            a.optBoolean("signed_in") -> {
                Text("Signed in as ${a.text("name")}")
                OutlinedButton({ s.work { api("sign_out") } }) { Text("Sign out") }
            }
            a.text("code").isNotEmpty() -> {
                Text("Enter this code on Roblox's page:")
                Text(a.text("code"), fontSize = 34.sp, fontFamily = FontFamily.Monospace)
                Button({ browse("https://www.roblox.com/crossdevicelogin/ConfirmCode") }) { Text("Open Roblox") }
                TextButton({ s.work { api("sign_in.cancel") } }) { Text("Cancel") }
            }
            else -> {
                Quiet("Optional. Opens animations and models your account may use. Roblox Creator never sees your password.")
                Button({ s.work { api("sign_in") } }, enabled = s.phase !in listOf("", "starting", "installing")) { Text("Sign in with a code") }
            }
        }
        if (a.text("note").isNotEmpty()) Quiet(a.text("note"))

        HorizontalDivider()
        Heading("What the director may do")
        Groups.forEach { (g, name) ->
            val now = s.settings.optJSONObject("permissions")?.text(g) ?: "deny"
            Column {
                Text(name)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf("allow" to "Allow", "ask" to "Ask me", "deny" to "Never").forEach { (v, n) ->
                        FilterChip(now == v, { change { (it.optJSONObject("permissions") ?: JSONObject().also { p -> it.put("permissions", p) }).put(g, v) } }, { Text(n) })
                    }
                }
            }
        }

        HorizontalDivider()
        Heading("A Rustudio editor")
        Quiet("Optional. Rustudio's own MCP server lets the director work in a place open there. Turn it on in Rustudio and copy its address and token.")
        var mcp by remember(s.settings.text("mcp_url")) { mutableStateOf(s.settings.text("mcp_url")) }
        OutlinedTextField(mcp, { mcp = it }, Modifier.fillMaxWidth().onFocusLost { if (mcp != s.settings.text("mcp_url")) change { it.put("mcp_url", mcp.trim()) } }, label = { Text("Address") }, placeholder = { Text("http://127.0.0.1:44755/mcp") }, singleLine = true)
        var token by remember { mutableStateOf(s.keys["mcp"]) }
        OutlinedTextField(token, { token = it; s.keys["mcp"] = it.trim() }, Modifier.fillMaxWidth(), label = { Text("Token") }, singleLine = true, visualTransformation = PasswordVisualTransformation())

        HorizontalDivider()
        Heading("About")
        Quiet("Roblox Creator is free software under the GNU GPL version 3. Its engine is Rustudio, by the Rustudio contributors, also under GPL-3.0. It isn't made or endorsed by Roblox or NVIDIA.")
        Row {
            TextButton({ browse("https://github.com/anrandaniel2/Ai-Generator") }) { Text("Source code") }
            TextButton({ browse("https://github.com/rustudio-org/rustudio") }) { Text("Rustudio") }
        }
        if (s.engine.text("gpu").isNotEmpty()) Quiet("Drawing with ${s.engine.text("gpu")}")
        if (picking) Sheet({ picking = false }) {
            Heading("Models")
            var find by remember { mutableStateOf("") }
            OutlinedTextField(find, { find = it }, Modifier.fillMaxWidth(), label = { Text("Search") }, singleLine = true)
            Quiet("The director needs a model that can use tools.")
            models.filter { find in it }.forEach { m ->
                TextButton({ picking = false; change { it.put("model", m) } }) { Text(m) }
            }
        }
    }
}
