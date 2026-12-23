package io.github.anrandaniel2.robloxcreator

import android.app.NotificationManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Check
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.LifecycleResumeEffect
import io.github.anrandaniel2.robloxcreator.aether.Button
import io.github.anrandaniel2.robloxcreator.aether.CatalogLoadingIndicator
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveIconButton
import io.github.anrandaniel2.robloxcreator.aether.ExpressiveListRow
import io.github.anrandaniel2.robloxcreator.aether.ExpressivePill
import io.github.anrandaniel2.robloxcreator.aether.OutlinedButton
import io.github.anrandaniel2.robloxcreator.aether.SettingsChoiceGroup
import io.github.anrandaniel2.robloxcreator.aether.SettingsExpressiveTheme
import io.github.anrandaniel2.robloxcreator.aether.SettingsGroup
import io.github.anrandaniel2.robloxcreator.aether.SettingsHeroBadge
import io.github.anrandaniel2.robloxcreator.aether.SettingsItemRow
import io.github.anrandaniel2.robloxcreator.aether.SettingsRailItem
import io.github.anrandaniel2.robloxcreator.aether.SettingsSectionLabel
import io.github.anrandaniel2.robloxcreator.aether.SettingsStatusPill
import io.github.anrandaniel2.robloxcreator.aether.SettingsTone
import io.github.anrandaniel2.robloxcreator.aether.Switch
import io.github.anrandaniel2.robloxcreator.aether.TextButton
import io.github.anrandaniel2.robloxcreator.aether.ThemePalette
import io.github.anrandaniel2.robloxcreator.aether.colorScheme
import io.github.anrandaniel2.robloxcreator.aether.navItem
import io.github.anrandaniel2.robloxcreator.aether.settingsEntrance
import io.github.anrandaniel2.robloxcreator.aether.settingsPanelBorder
import org.json.JSONArray
import org.json.JSONObject

/** `words` are what else someone might look for it by. */
private class Part(val id: String, val group: String, val title: String, val about: String, val icon: ImageVector, val tone: SettingsTone, val words: String)

private val Parts = listOf(
    Part("ai", "Director", "Model and provider", "Whose model directs, and your keys", Icons.Rounded.AutoAwesome, SettingsTone.PRIMARY, "nvidia nim openrouter api key vision address server"),
    Part("helpers", "Director", "Helpers", "Agents that work on parts of a film side by side", Icons.Rounded.Groups, SettingsTone.TERTIARY, "subagents parallel at once"),
    Part("permissions", "Director", "Permissions", "What it does on its own and what it asks", Icons.Rounded.Shield, SettingsTone.SECONDARY, "allow ask never luau scripts network approve"),
    Part("web", "Director", "Web search", "Where it looks things up", Icons.Rounded.Language, SettingsTone.PRIMARY, "internet brave tavily serper exa google key"),
    Part("phone", "Director", "This phone", "Commands on the phone itself, through Shizuku", Icons.Rounded.PhoneAndroid, SettingsTone.TERTIARY, "shizuku shell adb terminal"),
    Part("account", "Roblox", "Roblox account", "Sign in with the Roblox app", Icons.Rounded.AccountCircle, SettingsTone.PRIMARY, "sign in login quick code avatar"),
    Part("rustudio", "Roblox", "Rustudio editor", "Work in a place that is open in Rustudio", Icons.Rounded.Hub, SettingsTone.NEUTRAL, "mcp token address server"),
    Part("look", "App", "Appearance", "Theme, colours and motion", Icons.Rounded.Palette, SettingsTone.TERTIARY, "dark light black wallpaper palette wavy progress"),
    Part("background", "App", "In the background", "What goes on while you use other apps", Icons.Rounded.Notifications, SettingsTone.SECONDARY, "notification battery screen off running"),
    Part("about", "App", "About", "Licences and source code", Icons.Rounded.Info, SettingsTone.NEUTRAL, "version gpl mit rustudio aether"),
)

@Composable
fun SettingsPage(s: Studio, menu: (() -> Unit)?) = SettingsExpressiveTheme {
    var find by remember { mutableStateOf("") }
    val found = Parts.filter { p -> find.trim().split(' ').all { w -> "${p.title} ${p.about} ${p.words}".contains(w, true) } }
    BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.End))) {
        val rail = maxWidth >= 720.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
        // Beside a list something is always open.
        val part = Parts.firstOrNull { it.id == s.section } ?: if (rail) Parts[0] else null
        Column {
            Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                if (menu != null && part == null) ExpressiveIconButton(menu) { Icon(painterResource(R.drawable.ic_chat_menu), "Open the sidebar", Modifier.size(18.dp)) }
                else ExpressiveIconButton({ if (rail) s.section = ""; s.back() }) { Icon(Icons.AutoMirrored.Outlined.ArrowBack, "Back", Modifier.size(20.dp)) }
                Text(if (rail || part == null) "Settings" else part.title, Modifier.padding(horizontal = 6.dp), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold)
            }
            if (rail) Row(Modifier.fillMaxSize()) {
                Column(Modifier.width(280.dp).fillMaxHeight()) {
                    Search(find, { find = it }, "Search the settings", Modifier.padding(12.dp))
                    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 8.dp)) {
                        found.groupBy { it.group }.forEach { (g, parts) ->
                            Text(g, Modifier.padding(start = 12.dp, top = 14.dp, bottom = 6.dp), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                            parts.forEach { p ->
                                SettingsRailItem(p.id == part?.id, { s.section = p.id }, icon = { Icon(p.icon, null, Modifier.size(18.dp)) }) { Text(p.title, style = MaterialTheme.typography.labelLarge) }
                            }
                        }
                        if (found.isEmpty()) Quiet("Nothing by that name.", Modifier.padding(12.dp))
                    }
                }
                Opened(s, part, Modifier.weight(1f))
            } else Opened(s, part, Modifier.fillMaxSize()) {
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 32.dp).navigationBarsPadding()) {
                    Search(find, { find = it }, "Search the settings", Modifier.padding(vertical = 8.dp))
                    var n = 0
                    found.groupBy { it.group }.forEach { (g, parts) ->
                        SettingsSectionLabel(g)
                        SettingsGroup(Modifier.settingsEntrance(n++)) {
                            parts.forEach { p -> navItem(Parts.indexOf(p), p.tone, p.title, now(s, p) ?: p.about, { s.section = p.id }) { tint -> Icon(p.icon, null, Modifier.size(22.dp), tint = tint) } }
                        }
                    }
                    if (found.isEmpty()) Quiet("Nothing by that name.", Modifier.padding(12.dp))
                }
            }
        }
    }
}

/** How a part stands now, where that says more than what it is for. */
private fun now(s: Studio, p: Part): String? = when (p.id) {
    "ai" -> s.settings.text("model").substringAfterLast('/').ifEmpty { null }?.let { "$it · ${s.services.firstOrNull { v -> v.text("id") == s.settings.text("provider") }?.text("name")}" }
    "account" -> if (s.account.optBoolean("signed_in")) "Signed in as ${s.account.text("name")}" else null
    "web" -> s.choices.list("searches").firstOrNull { it.text("id") == s.settings.text("search") }?.text("name")
    "phone" -> if (Phone.state == Phone.State.Ready) "Connected through Shizuku" else null
    "helpers" -> if (s.settings.optJSONObject("helpers")?.optBoolean("on") == false) "Off" else null
    else -> null
}

/** One part, or the list where there is none; each slides in from its side. */
@Composable
private fun Opened(s: Studio, part: Part?, modifier: Modifier, list: @Composable () -> Unit = {}) {
    AnimatedContent(
        part, modifier,
        transitionSpec = {
            val d = if (targetState == null || initialState != null && Parts.indexOf(targetState) < Parts.indexOf(initialState)) -1 else 1
            (fadeIn(tween(220)) + slideInHorizontally(tween(240)) { d * it / 14 }) togetherWith (fadeOut(tween(140)) + slideOutHorizontally(tween(220)) { -d * it / 28 })
        },
        label = "settings",
    ) { p ->
        if (p == null) list() else Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState())) {
            Column(Modifier.widthIn(max = 720.dp).fillMaxWidth().padding(horizontal = 16.dp).padding(bottom = 48.dp).navigationBarsPadding(), Arrangement.spacedBy(12.dp)) {
                Row(Modifier.fillMaxWidth().padding(4.dp), Arrangement.spacedBy(18.dp), Alignment.CenterVertically) {
                    SettingsHeroBadge(Parts.indexOf(p), settingsScreen = true) { tint -> Icon(p.icon, null, Modifier.size(30.dp), tint = tint) }
                    Text(p.about, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                when (p.id) {
                    "ai" -> Ai(s)
                    "helpers" -> Helpers(s)
                    "permissions" -> Permissions(s)
                    "web" -> Web(s)
                    "phone" -> Handset(s)
                    "background" -> Background()
                    "account" -> Account(s)
                    "rustudio" -> Editor(s)
                    "look" -> Look(s)
                    else -> About(s)
                }
            }
        }
    }
}

@Composable
private fun Panel(n: Int, content: @Composable ColumnScope.() -> Unit) = Surface(
    Modifier.fillMaxWidth().settingsEntrance(n), RoundedCornerShape(24.dp), MaterialTheme.colorScheme.surfaceContainer, border = settingsPanelBorder(),
) { Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp), content = content) }

/** A row with a switch at its end. */
@Composable
private fun Flip(title: String, note: String?, on: Boolean, onChange: (Boolean) -> Unit) = SettingsItemRow(title, subtitle = note, trailing = { Switch(on, onChange) })

@Composable
private fun browser(): (String) -> Unit {
    val context = LocalContext.current
    return { url -> runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } }
}

private fun JSONObject.part(key: String): JSONObject = optJSONObject(key) ?: JSONObject().also { put(key, it) }

// The director ---------------------------------------------------------------

@Composable
private fun Ai(s: Studio) {
    val browse = browser()
    val provider = s.settings.text("provider")
    var picking by remember { mutableStateOf(false) }
    var adding by remember { mutableStateOf<JSONObject?>(null) }
    SettingsSectionLabel("Provider")
    SettingsGroup(Modifier.settingsEntrance(0)) {
        s.services.forEach { v ->
            val id = v.text("id")
            item({ if (id != provider) s.change { it.put("provider", id).put("model", if (id == "nvidia") "moonshotai/kimi-k3.1-pro" else "") } }, id == provider) {
                SettingsItemRow(
                    v.text("name"), subtitle = Uri.parse(v.text("url")).host,
                    leading = { RadioButton(id == provider, null) },
                    trailing = {
                        if (s.keyOf(id).isNotEmpty()) SettingsStatusPill("Key saved", true)
                        if (s.settings.list("providers").any { it.text("id") == id }) ExpressiveIconButton({ adding = v }) { Icon(Icons.Rounded.Edit, "Change ${v.text("name")}", Modifier.size(18.dp)) }
                    },
                )
            }
        }
        item({ adding = JSONObject() }) { SettingsItemRow("Add a provider", subtitle = "Any service with an OpenAI-style address", leading = { Icon(Icons.Rounded.Add, null) }) }
    }
    SettingsSectionLabel("Key")
    Panel(1) {
        key(provider) {
            var secret by remember { mutableStateOf(s.keyOf(provider)) }
            OutlinedTextField(secret, { secret = it; s.keys["key:$provider"] = it.trim() }, Modifier.fillMaxWidth(), label = { Text("API key") }, placeholder = { Text(if (provider == "nvidia") "nvapi-" else "sk-") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
        }
        Quiet("Kept encrypted on this device, and only sent to this provider.")
        when (provider) {
            "nvidia" -> TextButton({ browse("https://build.nvidia.com/settings/api-keys") }) { Text("Get a key from NVIDIA") }
            "openrouter" -> TextButton({ browse("https://openrouter.ai/keys") }) { Text("Get a key from OpenRouter") }
        }
    }
    SettingsSectionLabel("Model")
    SettingsGroup(Modifier.settingsEntrance(2)) {
        item({ picking = true }) { SettingsItemRow(s.settings.text("model").ifEmpty { "Choose a model" }, subtitle = "Needs to be able to use tools", trailing = { Icon(Icons.Rounded.UnfoldMore, "Choose the model") }) }
        item { Flip("It can see pictures", "The director then looks at its own shots.", s.settings.optBoolean("vision")) { on -> s.change { it.put("vision", on) } } }
    }
    if (picking) ModelSheet(s, provider, s.settings.text("model"), { p, m -> s.change { it.put("provider", p).put("model", m) } }) { picking = false }
    adding?.let { v -> ProviderSheet(s, v) { adding = null } }
}

@Composable
private fun ProviderSheet(s: Studio, v: JSONObject, onClose: () -> Unit) = Sheet(onClose) {
    var name by remember { mutableStateOf(v.text("name")) }
    var url by remember { mutableStateOf(v.text("url")) }
    val id = v.text("id")
    Heading(if (id.isEmpty()) "Add a provider" else v.text("name"))
    OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), label = { Text("Name") }, singleLine = true)
    OutlinedTextField(url, { url = it }, Modifier.fillMaxWidth(), label = { Text("Address") }, placeholder = { Text("https://api.example.com/v1") }, singleLine = true)
    Quiet("The part of the address before /chat/completions.")
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Button({
            s.change { all ->
                val list = all.array("providers")
                val taken = s.services.map { it.text("id") }
                val slug = name.trim().lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-').ifEmpty { "provider" }
                val next = obj("id" to id.ifEmpty { (1..99).map { if (it == 1) slug else "$slug-$it" }.first { it !in taken } }, "name" to name.trim(), "url" to url.trim().trimEnd('/'))
                val at = list.objects().indexOfFirst { it.text("id") == id }
                if (at >= 0) list.put(at, next) else list.put(next)
            }
            onClose()
        }, enabled = name.isNotBlank() && url.isNotBlank()) { Text("Save") }
        if (id.isNotEmpty()) TextButton({
            s.keys["key:$id"] = ""
            s.change { all ->
                all.put("providers", arr(all.list("providers").filter { it.text("id") != id }))
                if (all.text("provider") == id) all.put("provider", "nvidia").put("model", "moonshotai/kimi-k3.1-pro")
                all.part("helpers").let { if (it.text("provider") == id) it.put("provider", "").put("model", "") }
            }
            onClose()
        }) { Text("Remove") }
    }
}

/** The models a provider has, to look through or to type one's own. */
@Composable
fun ModelSheet(s: Studio, provider: String, model: String, onPick: (String, String) -> Unit, onClose: () -> Unit) {
    var of by remember { mutableStateOf(provider) }
    var models by remember { mutableStateOf<List<String>?>(null) }
    var why by remember { mutableStateOf("") }
    var find by remember { mutableStateOf("") }
    LaunchedEffect(of) {
        models = null
        why = ""
        try {
            models = (api("models", obj("provider" to of)) as JSONArray).strings().sorted()
        } catch (e: Refused) {
            models = emptyList()
            why = e.message ?: ""
        }
    }
    Sheet(onClose, scrolls = false) {
        Heading("Model")
        if (s.services.size > 1) SettingsChoiceGroup(s.services.map { it.text("id") to it.text("name") }, { it == of }, { of = it })
        Search(find, { find = it }, "Search, or type a model's name")
        val all = models
        val found = all.orEmpty().filter { m -> find.trim().split(' ').all { m.contains(it, true) } }
        if (all == null) Box(Modifier.fillMaxWidth().height(160.dp), Alignment.Center) { CatalogLoadingIndicator() }
        else LazyColumn(Modifier.weight(1f, false), rememberLazyListState(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            if (why.isNotEmpty()) item { Quiet(why, Modifier.padding(8.dp)) }
            val typed = find.trim()
            val rows = (if (typed.isNotEmpty() && typed !in found) listOf(typed) else emptyList()) + found
            items(rows.size, key = { rows[it] }) { i ->
                val m = rows[i]
                val mine = m == model && of == provider
                ExpressiveListRow(
                    i, rows.size, m.substringAfterLast('/'), subtitle = if (m !in found) "As typed" else m.substringBeforeLast('/', "").ifEmpty { null }, selected = mine, dense = true,
                    onClick = { onPick(of, m); onClose() },
                ) { if (mine) Icon(Icons.Outlined.Check, "In use", Modifier.size(18.dp)) else if (m.startsWith("moonshotai/kimi")) ExpressivePill("Suggested") }
            }
        }
    }
}

@Composable
private fun Helpers(s: Studio) {
    val h = s.settings.optJSONObject("helpers") ?: JSONObject()
    fun change(f: (JSONObject) -> Unit) = s.change { f(it.part("helpers")) }
    var picking by remember { mutableStateOf(false) }
    val own = h.text("model").isNotEmpty()
    SettingsGroup(Modifier.settingsEntrance(0)) {
        item { Flip("Let the director use helpers", "It hands parts of a film to them, such as one scene each. You see what each one does and can stop it.", h.optBoolean("on", true)) { on -> change { it.put("on", on) } } }
        if (h.optBoolean("on", true)) item { Flip("They may change the film", "Otherwise they only look things up for the director.", h.optBoolean("act", true)) { on -> change { it.put("act", on) } } }
    }
    AnimatedVisibility(h.optBoolean("on", true), enter = expandVertically() + fadeIn(), exit = shrinkVertically() + fadeOut()) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            SettingsSectionLabel("At the same time")
            SettingsChoiceGroup((1..6).map { it to "$it" }, { it == h.optInt("at_once", 3) }, { n -> change { it.put("at_once", n) } })
            Quiet("More of them finish sooner and use up your provider's limits faster.", Modifier.padding(horizontal = 4.dp))
            SettingsSectionLabel("Their model")
            SettingsGroup(Modifier.settingsEntrance(1)) {
                item({ change { it.put("provider", "").put("model", "") } }, !own) { SettingsItemRow("The director's", leading = { RadioButton(!own, null) }) }
                item({ picking = true }, own) {
                    SettingsItemRow(if (own) h.text("model").substringAfterLast('/') else "Another one", subtitle = if (own) s.services.firstOrNull { it.text("id") == h.text("provider") }?.text("name") else "A smaller, faster model is often enough", leading = { RadioButton(own, null) })
                }
            }
        }
    }
    if (picking) ModelSheet(s, h.text("provider").ifEmpty { s.settings.text("provider") }, h.text("model"), { p, m -> change { it.put("provider", p).put("model", m) } }) { picking = false }
}

private val Groups = listOf(
    Triple("read", "Look at the film and the library", null),
    Triple("edit", "Change the film", null),
    Triple("network", "Search and download from Roblox", "Only what Roblox gives to anyone, or to your account"),
    Triple("preview", "Look at frames in the engine", null),
    Triple("web", "Search and read the web", "Searches go to the service under Web search"),
    Triple("phone", "Run commands on this phone", "Needs Shizuku. Whatever deletes or changes things for good is always asked"),
    Triple("luau", "Run scripts in the running film", "You see each script before it runs"),
)

@Composable
private fun Permissions(s: Studio) {
    Groups.forEachIndexed { i, (g, name, note) ->
        val now = s.settings.optJSONObject("permissions")?.text(g) ?: "deny"
        Panel(i) {
            Column {
                Text(name, style = MaterialTheme.typography.titleMedium)
                if (note != null) Quiet(note)
            }
            SettingsChoiceGroup(listOf("allow" to "Allow", "ask" to "Ask me", "deny" to "Never"), { it == now }, { v -> s.change { it.part("permissions").put(g, v) } })
        }
    }
}

@Composable
private fun Web(s: Studio) {
    val now = s.settings.text("search")
    val all = listOf("" to "Free search engines") + s.choices.list("searches").map { it.text("id") to it.text("name") }
    SettingsGroup(Modifier.settingsEntrance(0)) {
        all.forEach { (id, name) ->
            item({ s.change { it.put("search", id) } }, id == now) {
                SettingsItemRow(name, subtitle = if (id.isEmpty()) "Needs nothing; may be refused when used a lot" else null, leading = { RadioButton(id == now, null) }, trailing = { if (id.isNotEmpty() && s.keys["search:$id"].isNotEmpty()) SettingsStatusPill("Key saved", true) })
            }
        }
    }
    if (now.isNotEmpty()) Panel(1) {
        key(now) {
            var secret by remember { mutableStateOf(s.keys["search:$now"]) }
            OutlinedTextField(secret, { secret = it; s.keys["search:$now"] = it.trim() }, Modifier.fillMaxWidth(), label = { Text("API key") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
        }
        Quiet("Kept encrypted on this device, and only sent to this service. The free engines step in when it doesn't answer.")
    }
}

/** Shizuku, step by step: there, running, allowed. */
@Composable
private fun Handset(s: Studio) {
    val context = LocalContext.current
    val browse = browser()
    LaunchedEffect(Unit) { Phone.refresh() }
    Panel(0) {
        when (Phone.state) {
            Phone.State.Missing -> {
                Text("Needs the Shizuku app", style = MaterialTheme.typography.titleMedium)
                Quiet("Shizuku lets an app run commands with the rights a computer has over adb, without root. Install it, start it as it explains, then come back.")
                Button({ browse("https://shizuku.rikka.app/download/") }) { Text("Get Shizuku") }
            }
            Phone.State.Asleep -> {
                Text("Shizuku isn't running", style = MaterialTheme.typography.titleMedium)
                Quiet("Start it in its app. Without root that is needed again after the phone restarts.")
                Button({ context.packageManager.getLaunchIntentForPackage(Phone.SHIZUKU)?.let(context::startActivity) }) { Text("Open Shizuku") }
            }
            Phone.State.Unasked -> {
                Text("Allow Roblox Creator", style = MaterialTheme.typography.titleMedium)
                Quiet("Shizuku is running and asks you once.")
                Button({ Phone.ask() }) { Text("Allow in Shizuku") }
            }
            Phone.State.Ready -> {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Shizuku", Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                    SettingsStatusPill("Connected", true)
                }
                Quiet("The director can now do things on this phone when you ask for them, such as opening a film in another app. You decide under Permissions how much it asks.")
                OutlinedButton({ s.section = "permissions" }) { Text("Permissions") }
            }
        }
    }
}

@Composable
private fun Background() {
    val context = LocalContext.current
    var seen by remember { mutableIntStateOf(0) }
    LifecycleResumeEffect(Unit) {
        seen++
        onPauseOrDispose {}
    }
    val (told, free) = remember(seen) {
        context.getSystemService(NotificationManager::class.java).areNotificationsEnabled() to
            context.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(context.packageName)
    }
    fun open(i: Intent) = runCatching { context.startActivity(i) }
    Panel(0) { Quiet("Directing, exporting and signing in go on when you leave the app or turn the screen off. A notification shows how far it is, lets you answer the director and stop it.") }
    SettingsGroup(Modifier.settingsEntrance(1)) {
        item({ open(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)) }) {
            SettingsItemRow("Notifications", subtitle = if (told) null else "Off: you won't see questions from the director", trailing = { SettingsStatusPill(if (told) "On" else "Off", told) })
        }
        item({ open(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)) }) {
            SettingsItemRow("Battery", subtitle = if (free) null else "If your phone stops long work, choose “Not optimised” for Roblox Creator", trailing = { SettingsStatusPill(if (free) "Unrestricted" else "Optimised", free) })
        }
    }
}

// Roblox ----------------------------------------------------------------------

@Composable
private fun Account(s: Studio) {
    val a = s.account
    val browse = browser()
    val clipboard = LocalClipboardManager.current
    Panel(0) {
        when {
            a.optBoolean("signed_in") -> {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(a.text("name"), Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
                    SettingsStatusPill("Signed in", true)
                }
                Quiet("Animations and models your account may use now load too.")
                OutlinedButton({ s.work { api("sign_out") } }) { Text("Sign out") }
            }
            a.text("code").isNotEmpty() -> {
                Text("Confirm it in the Roblox app", style = MaterialTheme.typography.titleMedium)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(a.text("code"), fontSize = 34.sp, fontFamily = FontFamily.Monospace, letterSpacing = 3.sp)
                    ExpressiveIconButton({ clipboard.setText(AnnotatedString(a.text("code"))); s.message = "Copied" }) { Icon(Icons.Outlined.ContentCopy, "Copy the code", Modifier.size(19.dp)) }
                }
                Quiet("Roblox opens with this code filled in. Confirm it there, then come back: it goes on waiting meanwhile, also when the app is closed. If it doesn't show: More, Settings, Quick Log In, and type it.")
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button({ s.openRoblox() }) { Text("Open Roblox") }
                    TextButton({ s.work { api("sign_in.cancel") } }) { Text("Cancel") }
                }
            }
            else -> {
                Text("Optional", style = MaterialTheme.typography.titleMedium)
                Quiet("Opens animations and models your account may use. You confirm it in the Roblox app, where you are already signed in; Roblox Creator never sees your password.")
                Button({ s.signIn() }, enabled = s.phase !in listOf("", "starting", "installing")) { Text("Sign in with the Roblox app") }
            }
        }
        if (a.text("note").isNotEmpty()) Quiet(a.text("note"))
    }
    if (s.noRoblox) AlertDialog(
        { s.noRoblox = false },
        title = { Text("The Roblox app isn't here") },
        text = { Text("Install it and sign in there, then try again. Or open Roblox on another phone: More, Settings, Quick Log In, and type the code.") },
        confirmButton = { TextButton({ s.noRoblox = false; browse("market://details?id=com.roblox.client") }) { Text("Get Roblox") } },
        dismissButton = { TextButton({ s.noRoblox = false }) { Text("Close") } },
    )
}

@Composable
private fun Editor(s: Studio) = Panel(0) {
    Quiet("Optional, and apart from the Rustudio tab, which needs nothing. Rustudio's own MCP server lets the director work in a place that is open in its editor. Turn it on there, and copy its address and token.")
    var mcp by remember(s.settings.text("mcp_url")) { mutableStateOf(s.settings.text("mcp_url")) }
    OutlinedTextField(mcp, { mcp = it }, Modifier.fillMaxWidth().onFocusLost { if (mcp != s.settings.text("mcp_url")) s.change { it.put("mcp_url", mcp.trim()) } }, label = { Text("Address") }, placeholder = { Text("http://127.0.0.1:44755/mcp") }, singleLine = true)
    var token by remember { mutableStateOf(s.keys["mcp"]) }
    OutlinedTextField(token, { token = it; s.keys["mcp"] = it.trim() }, Modifier.fillMaxWidth(), label = { Text("Token") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
}

// The app ----------------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Look(s: Studio) {
    val look = s.settings.optJSONObject("look") ?: JSONObject()
    fun change(f: (JSONObject) -> Unit) = s.change { f(it.part("look")) }
    SettingsSectionLabel("Theme")
    Column(Modifier.settingsEntrance(0), Arrangement.spacedBy(8.dp)) {
        listOf(
            listOf(Triple("system", "As the device", listOf(Color(0xFFF5F5F5), Color(0xFF1A1C1A))), Triple("light", "Light", listOf(Color(0xFFF5F5F5)))),
            listOf(Triple("dark", "Dark", listOf(Color(0xFF1A1C1A))), Triple("black", "Black", listOf(Color.Black))),
        ).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { row.forEach { (id, name, sample) -> ThemeCard(name, sample, look.text("theme").ifEmpty { "black" } == id, Modifier.weight(1f)) { change { it.put("theme", id) } } } }
        }
    }
    SettingsSectionLabel("Colours")
    Panel(1) {
        val palette = look.text("palette").ifEmpty { "FOREST" }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            ThemePalette.entries.forEach { p -> Swatch(p.colorScheme(true).primary, p.name.lowercase().replaceFirstChar { it.uppercase() }, palette == p.name) { change { it.put("palette", p.name) } } }
        }
        if (Build.VERSION.SDK_INT >= 31) Flip("From the wallpaper", null, palette == "wallpaper") { on -> change { it.put("palette", if (on) "wallpaper" else "FOREST") } }
    }
    SettingsGroup(Modifier.settingsEntrance(2)) {
        item { Flip("Wavy progress", null, look.optBoolean("wavy", true)) { on -> change { it.put("wavy", on) } } }
    }
}

@Composable
private fun ThemeCard(name: String, sample: List<Color>, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val corner by animateDpAsState(if (on) 28.dp else 16.dp, MaterialTheme.motionScheme.fastSpatialSpec(), label = "theme shape")
    val fill by animateColorAsState(if (on) scheme.secondaryContainer else scheme.surfaceContainerHigh, MaterialTheme.motionScheme.defaultEffectsSpec(), label = "theme fill")
    Surface(onClick, modifier, shape = RoundedCornerShape(corner.coerceAtLeast(0.dp)), color = fill, border = if (on) BorderStroke(2.dp, scheme.primary) else null) {
        Row(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Row(Modifier.size(34.dp).clip(CircleShape).border(1.dp, scheme.outlineVariant, CircleShape)) { sample.forEach { Box(Modifier.weight(1f).fillMaxHeight().background(it)) } }
            Text(name, style = MaterialTheme.typography.labelLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun Swatch(color: Color, name: String, on: Boolean, onClick: () -> Unit) {
    val corner by animateDpAsState(if (on) 14.dp else 22.dp, MaterialTheme.motionScheme.fastSpatialSpec(), label = "swatch")
    Box(Modifier.size(44.dp).clip(RoundedCornerShape(corner.coerceAtLeast(0.dp))).background(color).clickable(onClickLabel = name, onClick = onClick), Alignment.Center) {
        if (on) Icon(Icons.Outlined.Check, name, tint = Color.Black)
    }
}

@Composable
private fun About(s: Studio) {
    val browse = browser()
    Panel(0) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            Mark(44.dp)
            Column {
                Text("Roblox Creator", style = MaterialTheme.typography.titleLarge)
                Quiet("Not made or endorsed by Roblox or NVIDIA")
            }
        }
        Text("Free software under the GNU GPL version 3. Its engine is Rustudio, by the Rustudio contributors, also under GPL-3.0.")
        Text("The look and many of its components come from Aether, Copyright (c) 2026 Sanuu7, used under the MIT License. The text is set in Google Sans Flex (SIL Open Font License); some icons are from Lucide (ISC License).")
        Text("Songs and sounds are by many artists who gave them to the public domain (CC0), mostly on OpenGameArt and FreePD. Textures come from Poly Haven and particle sprites from Kenney (kenney.nl), both CC0; ready-made effects are by KanzeroG (roblox-vfx-animation) and from steal-a-template, both under the MIT License. Commands on the phone run through Shizuku (Apache License 2.0).")
        if (s.engine.text("gpu").isNotEmpty()) Quiet("Drawing with ${s.engine.text("gpu")}")
    }
    SettingsGroup(Modifier.settingsEntrance(1)) {
        listOf(
            "Source code and licences" to "https://github.com/anrandaniel2/Ai-Generator",
            "Rustudio" to "https://github.com/rustudio-org/rustudio",
            "Aether" to "https://github.com/aether-aiagent/aether",
            "Poly Haven" to "https://polyhaven.com",
        ).forEach { (name, url) -> item({ browse(url) }) { SettingsItemRow(name, trailing = { Icon(Icons.Rounded.OpenInNew, null, Modifier.size(18.dp)) }) } }
    }
}
