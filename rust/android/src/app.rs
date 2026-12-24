//! Projects on disk, the user's library, director runs and the engine behind
//! one function, `App::call`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use reel_director::{
    agent, compile,
    library::{Library, Query, CATEGORIES},
    maps, mcp,
    model::{Avatar, Project, Rig},
    net::{Assets, Http, Web},
    phone::Phone,
    place, roblox, sets, signin,
    tools::{adopt_animations, Permissions, Studio},
    textures, tunes, validate, vfx, view,
    voice::{self, Voices},
    web::{self, Browser, Search},
};
use reel_stage::{engine, mix, Engine, EngineAssets};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

const BASE: &[u8] = include_bytes!("../../../library/library.json");
/// Settings are marked with the version they were made for.
const SINCE: u32 = 5;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    /// The service the director's model runs on: one of `agent::PROVIDERS`
    /// or of `providers`.
    provider: String,
    providers: Vec<Provider>,
    model: String,
    vision: bool,
    helpers: Hands,
    look: Look,
    permissions: Permissions,
    /// A Rustudio editor's MCP server, when the user runs one.
    mcp_url: String,
    /// One of `web::SERVICES`; empty for the free search engines.
    search: String,
    since: u32,
}

impl Default for Settings {
    fn default() -> Self {
        let c = agent::Config::default();
        Settings { provider: agent::PROVIDERS[0].0.into(), providers: vec![], model: c.model, vision: c.vision, helpers: Hands::default(), look: Look::default(), permissions: Permissions::default(), mcp_url: String::new(), search: String::new(), since: SINCE }
    }
}

/// How the app looks.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Look {
    /// `black`, `dark`, `light` or `system`.
    theme: String,
    /// One of the app's palettes, or `wallpaper`.
    palette: String,
    /// Progress bars that wave.
    wavy: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look { theme: "black".into(), palette: "BLUE".into(), wavy: true }
    }
}

/// A service the user added: anything with an OpenAI-style chat API.
#[derive(Clone, Serialize, Deserialize)]
struct Provider {
    id: String,
    name: String,
    url: String,
}

/// The director's helpers.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Hands {
    on: bool,
    /// They may change the film, not only look things up.
    act: bool,
    at_once: usize,
    /// Empty for the director's own.
    provider: String,
    model: String,
}

impl Default for Hands {
    fn default() -> Self {
        Hands { on: true, act: true, at_once: 3, provider: String::new(), model: String::new() }
    }
}

impl Settings {
    fn services(&self) -> Vec<Provider> {
        agent::PROVIDERS.iter().map(|p| Provider { id: p.0.into(), name: p.1.into(), url: p.2.into() }).chain(self.providers.iter().cloned()).collect()
    }

    /// What an agent runs on. `keys` holds a key for each service.
    fn config(&self, provider: &str, model: &str, keys: &Value) -> Result<agent::Config, String> {
        let p = self.services().into_iter().find(|p| p.id == provider).ok_or_else(|| format!("the provider '{provider}' is gone; pick another in Settings"))?;
        let key = keys[provider].as_str().unwrap_or("").trim().to_string();
        Ok(agent::Config { service: p.name, url: p.url, key, model: model.into(), vision: self.vision, ..Default::default() })
    }
}

struct Open {
    id: String,
    project: Project,
}

/// One run of the director, watched from the app.
#[derive(Default)]
struct Run {
    on: AtomicBool,
    stop: AtomicBool,
    log: Mutex<Vec<Value>>,
    ask: Mutex<Ask>,
    answered: Condvar,
    /// Helpers ask one after another.
    asking: Mutex<()>,
    helpers: Mutex<Vec<Helper>>,
    /// The director's plan.
    plan: Mutex<Vec<agent::Task>>,
}

/// A helper as its card shows it.
#[derive(Clone, Serialize)]
struct Helper {
    id: u32,
    title: String,
    task: String,
    model: String,
    /// `running`, `done`, `failed` or `stopped`.
    state: &'static str,
    steps: usize,
    /// What it is doing, then what it handed back.
    now: String,
    #[serde(skip)]
    stop: bool,
}

impl Run {
    fn goes_on(&self, agent: u32) -> bool {
        !self.stop.load(Ordering::SeqCst) && !lock(&self.helpers).iter().any(|h| h.id == agent && h.stop)
    }

    fn hear(&self, agent: u32, e: &agent::Event) -> bool {
        use agent::Event::*;
        if let Plan { steps } = e {
            *lock(&self.plan) = steps.clone();
            return self.goes_on(agent);
        }
        let mut line = json!(e);
        line["agent"] = agent.into();
        lock(&self.log).push(line);
        let mut all = lock(&self.helpers);
        if let Began { title, task, model } = e {
            all.push(Helper { id: agent, title: title.clone(), task: task.clone(), model: model.clone(), state: "running", steps: 0, now: String::new(), stop: false });
        }
        if let Some(h) = all.iter_mut().find(|h| h.id == agent) {
            match e {
                Calls { tool, .. } => {
                    h.steps += 1;
                    h.now = tool.replace('_', " ");
                }
                Says { text } => h.now = text.clone(),
                Waiting { why } => h.now = why.clone(),
                Ended { ok, text } => {
                    h.state = if h.stop { "stopped" } else if *ok { "done" } else { "failed" };
                    h.now = text.clone();
                }
                _ => {}
            }
        }
        drop(all);
        self.goes_on(agent)
    }
}

/// Keeps the film in the engine up with the project while the user watches
/// it being made.
#[derive(Default)]
struct Live {
    want: Mutex<Want>,
    wake: Condvar,
    /// Why the last change couldn't be shown.
    note: Mutex<String>,
    busy: AtomicBool,
}

#[derive(Default)]
struct Want {
    on: bool,
    changed: bool,
    /// What the director has just worked on: a scene and a thing in it.
    attend: Option<(String, String)>,
    /// To select once it is there.
    select: Option<String>,
}

impl Live {
    fn tell(&self, f: impl FnOnce(&mut Want)) {
        let mut w = lock(&self.want);
        f(&mut w);
        w.changed = true;
        self.wake.notify_all();
    }

    fn work(&self, engine: Engine, open: Arc<Mutex<Option<Open>>>, library: Arc<Mutex<Library>>, dir: PathBuf) {
        loop {
            let (attend, select) = {
                let mut w = lock(&self.want);
                while !w.on || !w.changed {
                    w = self.wake.wait(w).unwrap_or_else(|e| e.into_inner());
                }
                w.changed = false;
                (w.attend.take(), w.select.take())
            };
            let Some((id, project)) = lock(&open).as_ref().map(|o| (o.id.clone(), o.project.clone())) else { continue };
            let lib = lock(&library).clone();
            self.busy.store(true, Ordering::SeqCst);
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine.show(&project, &lib, &dir.join("projects").join(id), false))).unwrap_or_else(|_| Err("the change couldn't be shown".into()));
            self.busy.store(false, Ordering::SeqCst);
            log::info!("reel: shown {:?}, {:?}", r, engine.state().phase);
            *lock(&self.note) = r.err().unwrap_or_default();
            let mut v = lock(&engine.view);
            if let Some((scene, id)) = attend {
                v.attend(&scene, &id);
            }
            if let Some(id) = select {
                v.select(&id);
            }
        }
    }
}

/// A sign-in under way, kept in a file: the Roblox app, where it is
/// confirmed, may push this one out of memory.
#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    pending: signin::Pending,
    /// Seconds since 1970.
    began: u64,
    /// Once confirmed, until Rustudio has taken it over.
    session: Option<String>,
}

#[derive(Default)]
struct Signing {
    /// Counts up when a sign-in begins or is given up, which ends the one before.
    turn: u64,
    code: String,
    note: String,
}

fn seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Codes work for about five minutes.
const CODE_LASTS: u64 = 600;

/// Follows a code until there is a session, and hands that to Rustudio.
fn follow(http: &dyn Http, engine: &Engine, file: &Path, sign: &Mutex<Signing>, turn: u64, mut kept: Kept) {
    let mine = || lock(sign).turn == turn;
    let rest = |s: u64| {
        for _ in 0..s * 4 {
            if mine() {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
    };
    // (under the lock, so a sign-in begun meanwhile keeps its own file)
    let say = |code: &str, note: &str| {
        let mut s = lock(sign);
        if s.turn == turn {
            (s.code, s.note) = (code.into(), note.into());
            if code.is_empty() {
                let _ = std::fs::remove_file(file);
            }
        }
    };
    let code = kept.pending.code.clone();
    while kept.session.is_none() {
        if !mine() {
            return;
        }
        match signin::look(http, &kept.pending) {
            Ok(signin::Step::Waiting) => say(&code, ""),
            Ok(signin::Step::Linked(who)) => say(&code, &if who.is_empty() { "Now confirm it in Roblox.".to_string() } else { format!("Now confirm it in Roblox as {who}.") }),
            Ok(signin::Step::Session(s)) => {
                kept.session = Some(s);
                if mine() {
                    let _ = save(file, &serde_json::to_vec(&kept).unwrap());
                }
            }
            Ok(signin::Step::Ended(why)) => return say("", &why),
            Err(e) if seconds() > kept.began + CODE_LASTS => return say("", &format!("Roblox can't be reached: {e}")),
            Err(_) => say(&code, "Waiting for the connection to Roblox"),
        }
        if kept.session.is_none() {
            rest(2);
        }
    }
    let session = kept.session.unwrap_or_default();
    let mut why = String::new();
    for wait in [0, 3, 6, 12, 20] {
        rest(wait);
        say(&code, "Confirmed. Signing in");
        while ["starting", "installing"].contains(&engine.state().phase.as_str()) && mine() {
            rest(1);
        }
        if !mine() {
            return;
        }
        if let Err(e) = engine.use_session(session.clone()) {
            why = e;
            continue;
        }
        why = "Roblox didn't answer".into();
        for _ in 0..60 {
            rest(1);
            let a = engine.state().account;
            if a.signed_in {
                return say("", "");
            }
            if !a.note.is_empty() {
                why = a.note;
                break;
            }
        }
    }
    say("", &why);
}

/// The scene and thing a tool is about, for the camera to go there.
fn subject(tool: &str, args: &Value) -> Option<(String, String)> {
    let scene = args["scene"].as_str().unwrap_or("").to_string();
    let of = |kind: &str, k: &str| args[k].as_str().map(|id| format!("{kind}:{id}")).unwrap_or_default();
    Some(match tool {
        "write_scene" => (args["id"].as_str()?.into(), String::new()),
        "create_character" => (compile::LINEUP.into(), of("character", "id")),
        "build_object" | "edit_object" => (scene, of("object", "id")),
        "place_character" | "move_character" | "apply_animation" => (scene, of("character", "character")),
        "add_effect" if args["on"].is_string() => (scene, of("character", "on")),
        "edit_place" | "edit_set_part" | "add_camera" | "add_line" | "add_sound" | "add_effect" | "capture_preview" => (scene, String::new()),
        _ => return None,
    })
}

#[derive(Default)]
struct Ask {
    question: Option<Value>,
    answer: Option<bool>,
}

pub struct App {
    dir: PathBuf,
    cache: PathBuf,
    http: Arc<dyn Http>,
    assets: Arc<dyn Assets>,
    pub engine: Option<Engine>,
    base: HashSet<u64>,
    library: Arc<Mutex<Library>>,
    open: Arc<Mutex<Option<Open>>>,
    settings: Mutex<Settings>,
    run: Arc<Run>,
    live: Arc<Live>,
    sign: Arc<Mutex<Signing>>,
    /// The phone's shell, for when the user lets the director use it.
    phone: Option<Arc<dyn Phone>>,
    /// What the user changed: before and after, newest last.
    done: Mutex<Vec<(Project, Project)>>,
    undone: Mutex<Vec<(Project, Project)>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn arg<T: DeserializeOwned>(v: &Value, k: &str) -> Result<T, String> {
    serde_json::from_value(v[k].clone()).map_err(|e| format!("'{k}': {e}"))
}

fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str, String> {
    v[k].as_str().ok_or_else(|| format!("'{k}' is missing"))
}

/// Writes next to the file first, so a full disk or a killed app never
/// leaves half a project.
fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let e = |e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(path.parent().unwrap()).map_err(e)?;
    let part = path.with_extension("part");
    std::fs::write(&part, bytes).map_err(e)?;
    std::fs::rename(&part, path).map_err(e)
}

fn save_project(dir: &Path, o: &Open) -> Result<(), String> {
    save(&dir.join("projects").join(&o.id).join("project.json"), &serde_json::to_vec_pretty(&o.project).unwrap())
}

/// The conversation about a film, kept beside it. What the director wrote in
/// its tools is in the film already: long arguments are left out.
fn save_chat(folder: &Path, log: &[Value]) -> Result<(), String> {
    let lines: Vec<Value> = log[log.len().saturating_sub(600)..]
        .iter()
        .cloned()
        .map(|mut l| {
            if l["args"].to_string().len() > 2000 {
                if let Some(a) = l["args"].as_object_mut() {
                    a.retain(|_, v| !v.is_array() && !v.is_object() && v.as_str().is_none_or(|s| s.len() < 400));
                }
            }
            l
        })
        .collect();
    save(&folder.join("chat.json"), &serde_json::to_vec(&lines).unwrap())
}

/// What the user's library adds to the built-in one.
fn save_library(dir: &Path, base: &HashSet<u64>, l: &Library) -> Result<(), String> {
    let own = Library {
        entries: l.entries.iter().filter(|e| !base.contains(&e.id)).cloned().collect(),
        favorites: l.favorites.clone(),
        collections: l.collections.clone(),
        ..Default::default()
    };
    save(&dir.join("library.json"), &serde_json::to_vec(&own).unwrap())
}

fn slug(title: &str) -> String {
    let s: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "film".into() } else { s.chars().take(40).collect() }
}

/// The compiled film, for the timeline: who does what when, with every
/// length filled in.
fn timeline(p: &Project, l: &Library) -> Value {
    let c = compile::compile(p, l);
    let r = validate::check(p, l);
    let names: serde_json::Map<String, Value> = c.clips.iter().filter_map(|id| Some((id.to_string(), p.animation(*id).or_else(|| l.get(*id))?.name.clone().into())))
        // (and the catalogue's sounds by their titles)
        .chain(p.scenes.iter().flat_map(|s| &s.sounds).filter_map(|s| Some((s.sound.clone(), tunes::get(&s.sound)?.title.into()))))
        .collect();
    // Lines that somebody has a voice for but that aren't recorded as they are.
    let unspoken: usize = p.scenes.iter().flat_map(|s| &s.dialogue).filter(|d| p.take(d).is_some() && p.recording(d).is_none()).count();
    json!({ "unspoken": unspoken, "names": names, "scenes": c.scenes, "length": p.duration(), "problems": r.problems, "notes": r.notes })
}

impl App {
    /// `engine` is None in tests.
    pub fn new(dir: PathBuf, cache: PathBuf, http: Arc<dyn Http>, assets: Arc<dyn Assets>, engine: Option<Engine>) -> Result<App, String> {
        let mut library = Library::from_json(BASE)?;
        let base = library.entries.iter().map(|e| e.id).collect();
        if let Ok(own) = std::fs::read(dir.join("library.json")) {
            // (a damaged file costs the additions, not the app)
            if let Ok(own) = Library::from_json(&own) {
                own.entries.into_iter().for_each(|e| library.merge(e));
                library.favorites = own.favorites;
                library.collections = own.collections;
            }
        }
        let kept: Option<Value> = std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let mut settings: Settings = kept.clone().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        if kept.is_none_or(|v| v["since"].is_null()) {
            // From before 0.5: green was what one got without choosing, and a
            // demo film came with the app.
            if settings.look.palette == "FOREST" {
                settings.look.palette = Look::default().palette;
            }
            let demo = dir.join("projects/the-empty-seat");
            let is = |v: Value| v["scenes"].as_array().is_some_and(|s| s.iter().map(|s| s["id"].as_str().unwrap_or("")).eq(["arrival", "laughter", "night", "show", "friends"]));
            if std::fs::read(demo.join("project.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).is_some_and(is) {
                let _ = std::fs::remove_dir_all(&demo);
            }
            save(&dir.join("settings.json"), &serde_json::to_vec_pretty(&settings).unwrap())?;
        }
        std::fs::create_dir_all(dir.join("projects")).map_err(|e| e.to_string())?;
        settings.permissions.complete();
        let app = App {
            dir,
            cache,
            http,
            assets,
            engine,
            base,
            library: Arc::new(Mutex::new(library)),
            open: Default::default(),
            settings: Mutex::new(settings),
            run: Default::default(),
            live: Default::default(),
            sign: Default::default(),
            phone: None,
            done: Default::default(),
            undone: Default::default(),
        };
        if let Some(engine) = app.engine.clone() {
            let (live, open, library, dir) = (app.live.clone(), app.open.clone(), app.library.clone(), app.dir.clone());
            std::thread::Builder::new().name("reel-live".into()).stack_size(8 << 20).spawn(move || live.work(engine, open, library, dir)).map_err(|e| e.to_string())?;
        }
        // A sign-in that was under way when the app was stopped goes on.
        if let Some(kept) = std::fs::read(app.dir.join("signin.json")).ok().and_then(|b| serde_json::from_slice::<Kept>(&b).ok()).filter(|k| seconds() < k.began + CODE_LASTS) {
            let _ = app.sign_in(kept);
        }
        Ok(app)
    }

    fn sign_in(&self, kept: Kept) -> Result<(), String> {
        let engine = self.engine()?.clone();
        let file = self.dir.join("signin.json");
        save(&file, &serde_json::to_vec(&kept).unwrap())?;
        let turn = {
            let mut s = lock(&self.sign);
            *s = Signing { turn: s.turn + 1, code: kept.pending.code.clone(), note: String::new() };
            s.turn
        };
        let (http, sign) = (self.http.clone(), self.sign.clone());
        std::thread::Builder::new().name("reel-sign-in".into()).spawn(move || follow(&*http, &engine, &file, &sign, turn, kept)).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn start(dir: PathBuf, cache: PathBuf, phone: Option<Arc<dyn Phone>>) -> Result<App, String> {
        let engine = Engine::start(engine::Options { scratch: cache.join("reel"), account: true, size: [1280, 720] });
        let mut app = App::new(dir, cache, Arc::new(Web::default()), Arc::new(EngineAssets), Some(engine))?;
        app.phone = phone;
        Ok(app)
    }

    fn folder(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(format!("'{id}' is not a project"));
        }
        Ok(self.dir.join("projects").join(id))
    }

    fn engine(&self) -> Result<&Engine, String> {
        self.engine.as_ref().ok_or_else(|| "no engine is running".into())
    }

    fn with<T>(&self, f: impl FnOnce(&mut Open) -> Result<T, String>) -> Result<T, String> {
        f(lock(&self.open).as_mut().ok_or("no project is open")?)
    }

    /// A change the user makes, which can be taken back. Works while the
    /// director does: its own changes are brought together with this one.
    fn user<T>(&self, f: impl FnOnce(&mut Project) -> Result<T, String>) -> Result<T, String> {
        let r = self.with(|o| {
            let before = o.project.clone();
            let r = f(&mut o.project);
            if r.is_err() {
                o.project = before;
            } else if o.project != before {
                save_project(&self.dir, o)?;
                let mut done = lock(&self.done);
                done.push((before, o.project.clone()));
                if done.len() > 50 {
                    done.remove(0);
                }
                lock(&self.undone).clear();
            }
            r
        });
        self.live.tell(|_| ());
        r
    }

    /// Takes back the user's last change (or makes it again) and leaves what
    /// came after it from others.
    fn step_back(&self, back: bool) -> Result<bool, String> {
        let (from, to) = if back { (&self.done, &self.undone) } else { (&self.undone, &self.done) };
        let Some((before, after)) = lock(from).pop() else { return Ok(false) };
        self.with(|o| {
            o.project = if back { view::merged(&after, &before, &o.project) } else { view::merged(&before, &after, &o.project) };
            save_project(&self.dir, o)
        })?;
        lock(to).push((before, after));
        self.live.tell(|_| ());
        Ok(true)
    }

    /// A change by hand to what is selected in the live view.
    fn by_hand(&self, scene: &str, id: &str, t: f32, e: &view::Edit) -> Result<(), String> {
        if scene == compile::LINEUP {
            return Err("this is only the line-up; people can be placed once there is a scene".into());
        }
        let l = lock(&self.library).clone();
        let next = self.user(|p| view::change(p, &l, scene, id, t, e))?;
        if next != id {
            self.live.tell(|w| w.select = Some(next));
        }
        Ok(())
    }

    /// The engine goes to something else.
    fn live_off(&self) -> Result<&Engine, String> {
        let e = self.engine()?;
        lock(&self.live.want).on = false;
        lock(&e.view).on = false;
        Ok(e)
    }

    fn fresh(&self, o: Open) {
        *lock(&self.open) = Some(o);
        lock(&self.done).clear();
        lock(&self.undone).clear();
        lock(&self.run.log).clear();
        lock(&self.run.helpers).clear();
        lock(&self.run.plan).clear();
    }

    fn idle(&self) -> Result<(), String> {
        if self.run.on.load(Ordering::SeqCst) { Err("the director is working on this film; stop it first".into()) } else { Ok(()) }
    }

    /// A studio on the open project; what it changes comes back with `keep`.
    /// `keys` holds the user's keys: `nvidia` also speaks the lines.
    fn studio(&self, keys: &Value) -> Result<Studio, String> {
        let (id, project) = self.with(|o| Ok((o.id.clone(), o.project.clone())))?;
        let mut st = Studio::new(project, lock(&self.library).clone(), self.folder(&id)?, self.http.clone(), self.assets.clone());
        st.engine = self.engine.clone().map(|e| Arc::new(e) as Arc<dyn reel_director::tools::Engine>);
        // (animations made for one film are there for the next)
        st.clips = self.dir.join("clips");
        st.voices = self.voices(keys);
        let service = lock(&self.settings).search.clone();
        st.browser = Arc::new(Browser::new(self.http.clone(), Search { key: keys[format!("search:{service}")].as_str().unwrap_or("").trim().into(), service }));
        Ok(st)
    }

    fn voices(&self, keys: &Value) -> Option<Arc<Voices>> {
        let key = keys["nvidia"].as_str().unwrap_or("").trim();
        (!key.is_empty()).then(|| Arc::new(Voices::new(self.http.clone(), key)))
    }

    fn keep(&self, base: &Project, st: Studio) -> Result<(), String> {
        self.user(|p| {
            *p = view::merged(base, &st.project, p);
            Ok(())
        })?;
        let mut l = lock(&self.library);
        // Favourites may have changed meanwhile; only entries come from a run.
        st.library.entries.into_iter().filter(|e| !self.base.contains(&e.id)).for_each(|e| l.merge(e));
        save_library(&self.dir, &self.base, &l)
    }

    /// Runs `op` with `a`. Slow for anything that loads or renders: call it
    /// off the main thread.
    pub fn call(&self, op: &str, a: &Value) -> Result<Value, String> {
        Ok(match op {
            "state" => {
                let from = a["from"].as_u64().unwrap_or(0) as usize;
                let log = lock(&self.run.log);
                json!({
                    "engine": self.engine.as_ref().map(|e| {
                        let mut v = json!(e.state());
                        let s = lock(&self.sign);
                        if !s.code.is_empty() {
                            v["account"]["code"] = s.code.clone().into();
                            // Roblox's app opens this at its own page for the code.
                            v["account"]["link"] = format!("roblox://navigation/crossdevice?code={}", s.code).into();
                        }
                        if !s.code.is_empty() || !s.note.is_empty() {
                            v["account"]["note"] = s.note.clone().into();
                        }
                        v
                    }),
                    "directing": self.run.on.load(Ordering::SeqCst),
                    "log": log.get(from.min(log.len())..),
                    "ask": lock(&self.run.ask).question,
                    "helpers": *lock(&self.run.helpers), "plan": *lock(&self.run.plan),
                    "undo": lock(&self.done).len(), "redo": lock(&self.undone).len(),
                    "live": match (&self.engine, lock(&self.live.want).on) {
                        (Some(e), true) => {
                            let p = lock(&self.open).as_ref().map(|o| o.project.clone()).unwrap_or_default();
                            let mut v = lock(&e.view).state(&p);
                            v["busy"] = self.live.busy.load(Ordering::SeqCst).into();
                            v["note"] = lock(&self.live.note).clone().into();
                            v
                        }
                        _ => Value::Null,
                    },
                })
            }

            // Projects
            "projects" => {
                let mut list: Vec<(std::time::SystemTime, Value)> = std::fs::read_dir(self.dir.join("projects"))
                    .map_err(|e| e.to_string())?
                    .flatten()
                    .filter_map(|d| {
                        let f = d.path().join("project.json");
                        let p: Project = serde_json::from_slice(&std::fs::read(&f).ok()?).ok()?;
                        let when = f.metadata().and_then(|m| m.modified()).ok()?;
                        Some((when, json!({ "id": d.file_name().to_string_lossy(), "title": p.title, "story": p.story, "scenes": p.scenes.len(), "seconds": p.duration(), "characters": p.characters.len() })))
                    })
                    .collect();
                list.sort_by_key(|p| std::cmp::Reverse(p.0));
                list.into_iter().map(|p| p.1).collect()
            }
            "project.new" => {
                self.idle()?;
                let title = a["title"].as_str().unwrap_or("").trim();
                let first = slug(title);
                let id = (1..).map(|n| if n == 1 { first.clone() } else { format!("{first}-{n}") }).find(|i| !self.dir.join("projects").join(i).exists()).unwrap();
                let o = Open { id: id.clone(), project: Project { title: if title.is_empty() { "Untitled film".into() } else { title.into() }, ..Default::default() } };
                save_project(&self.dir, &o)?;
                self.fresh(o);
                json!({ "id": id })
            }
            "project.open" => {
                let id = text(a, "id")?;
                if lock(&self.open).as_ref().is_none_or(|o| o.id != id) {
                    self.idle()?;
                    let f = self.folder(id)?.join("project.json");
                    let project = std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())).map_err(|e| format!("{}: {e}", f.display()))?;
                    self.fresh(Open { id: id.into(), project });
                    // (a damaged conversation costs itself, not the film)
                    *lock(&self.run.log) = std::fs::read(f.with_file_name("chat.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                    let mut log = lock(&self.run.log);
                    // The phone ended the app in the middle of it: say so, and it can go on.
                    if log.last().is_some_and(|l| !["done", "failed"].iter().any(|e| l["event"] == *e)) {
                        log.push(json!({ "event": "failed", "why": "The app was closed before the film was done. What it had made is kept.", "agent": 0 }));
                    }
                }
                self.call("project", &Value::Null)?
            }
            "project" => {
                let l = lock(&self.library);
                self.with(|o| Ok(json!({ "id": o.id, "project": o.project, "timeline": timeline(&o.project, &l) })))?
            }
            // `base` is what the user was looking at when they changed it.
            "project.put" => {
                let project: Project = arg(a, "project")?;
                let base: Option<Project> = if a["base"].is_null() { None } else { Some(arg(a, "base")?) };
                if base.is_none() {
                    self.idle()?;
                }
                let l = lock(&self.library).clone();
                self.user(|p| {
                    *p = view::merged(base.as_ref().unwrap_or(p), &project, p);
                    adopt_animations(p, &l);
                    Ok(())
                })?;
                self.call("project", &Value::Null)?
            }
            "undo" | "redo" => {
                self.step_back(op == "undo")?;
                self.call("project", &Value::Null)?
            }
            "project.delete" => {
                self.idle()?;
                let id = text(a, "id")?;
                std::fs::remove_dir_all(self.folder(id)?).map_err(|e| e.to_string())?;
                let mut o = lock(&self.open);
                if o.as_ref().is_some_and(|o| o.id == id) {
                    *o = None;
                }
                Value::Null
            }
            // The same checked tools the director has.
            "tool" => {
                let mut st = self.studio(&a["keys"])?;
                let base = st.project.clone();
                // The user's own tap is the permission.
                st.permissions.0.values_mut().for_each(|p| *p = reel_director::tools::Permission::Allow);
                let r = st.call(text(a, "name")?, &a["args"])?;
                self.keep(&base, st)?;
                r.value
            }
            "project.import" => {
                let bytes = std::fs::read(text(a, "path")?).map_err(|e| e.to_string())?;
                let mut st = self.studio(&Value::Null)?;
                let base = st.project.clone();
                let name = text(a, "name")?;
                let stem = name.rsplit_once('.').map_or(name, |n| n.0);
                let first = slug(stem);
                let id = (1..).map(|n| if n == 1 { first.clone() } else { format!("{first}-{n}") }).find(|i| !st.project.models.iter().any(|m| &m.id == i)).unwrap();
                let m = json!(st.import(&id, stem, 0, &bytes)?);
                self.keep(&base, st)?;
                m
            }
            // A place file, for Rustudio or Roblox Studio.
            "project.place" => {
                let l = lock(&self.library).clone();
                let (p, dir) = self.with(|o| Ok((o.project.clone(), o.id.clone()))).and_then(|(p, id)| Ok((p, self.folder(&id)?)))?;
                let b = place::build(&p, &l, &dir)?;
                std::fs::write(text(a, "path")?, b.bytes).map_err(|e| e.to_string())?;
                Value::Null
            }

            // What there is to choose from
            "choices" => json!({
                "environments": sets::all(&lock(&self.open).as_ref().map(|o| o.project.clone()).unwrap_or_default()).map(|s| json!({
                    "own": !sets::IDS.contains(&s.id.as_str()), "id": s.id, "name": s.name, "about": s.about,
                    "marks": s.marks.iter().map(|m| json!({ "name": m.name, "note": m.note, "seat": m.seat.is_some() })).collect::<Vec<_>>()
                })).collect::<Vec<_>>(),
                "materials": sets::MATERIALS.iter().map(|m| m.0).collect::<Vec<_>>(),
                "scenery": maps::SCENERY.iter().map(|s| json!({ "id": s.0, "about": s.1 })).collect::<Vec<_>>(),
                "vfx_kinds": vfx::KINDS, "vfx_order": vfx::keys(),
                "holds": reel_director::avatar::HOLDS.iter().map(|h| h.0).collect::<Vec<_>>(),
                "effects": compile::EFFECTS, "moods": compile::MOODS, "transitions": compile::TRANSITIONS,
                "categories": CATEGORIES.iter().map(|c| c.0).collect::<Vec<_>>(),
                "sounds": lock(&self.library).sounds, "wardrobe": lock(&self.library).wardrobe,
                "tunes": tunes::count(), "tones": voice::TONES,
                "searches": web::SERVICES.iter().map(|s| json!({ "id": s.0, "name": s.1 })).collect::<Vec<_>>(),
            }),
            "sounds" => json!(tunes::search(a["text"].as_str().unwrap_or(""), a["kind"].as_str().unwrap_or(""), 0.0, 0.0, 40)),
            // A sound's file, to listen to it before it is chosen.
            "sounds.file" => {
                let key = text(a, "key")?;
                let dir = self.cache.join("heard");
                match tunes::get(key) {
                    Some(t) => {
                        t.fetch(&*self.http, &dir)?;
                        t.file(&dir).to_string_lossy().into()
                    }
                    None => {
                        let file = dir.join(format!("{}.wav", slug(key)));
                        save(&file, &reel_director::sfx::wav(key).ok_or_else(|| format!("no sound called '{key}'"))?)?;
                        file.to_string_lossy().into()
                    }
                }
            }
            "voices" => self.voices(&a["keys"]).ok_or("Add your NVIDIA API key in Settings first: its text to speech uses the same one.")?.list(a["language"].as_str().unwrap_or(""))?,
            // One voice saying something, as a file.
            "voices.try" => {
                let take = voice::Take { voice: text(a, "voice")?.into(), tone: a["tone"].as_str().unwrap_or("").into(), pitch: a["pitch"].as_f64().unwrap_or(1.0) as f32, text: text(a, "text")?.into() };
                let dir = self.cache.join("heard");
                self.voices(&a["keys"]).ok_or("Add your NVIDIA API key in Settings first: its text to speech uses the same one.")?.record(&dir, &take)?;
                dir.join("voices").join(format!("{}.wav", take.id())).to_string_lossy().into()
            }

            // The animation library
            "library.search" => {
                let q: Query = if a["query"].is_null() { Query::default() } else { arg(a, "query")? };
                let l = lock(&self.library);
                let found = l.search(&q);
                json!({
                    "total": l.entries.len(),
                    "results": found.iter().map(|e| {
                        let mut v = json!(e);
                        v["favorite"] = l.favorites.contains(&e.id).into();
                        v["thumbnail_id"] = e.thumbnail_id().into();
                        v["collections"] = l.collections.iter().filter(|c| c.1.contains(&e.id)).map(|c| c.0.clone()).collect();
                        v
                    }).collect::<Vec<_>>(),
                    "collections": l.collections.keys().collect::<Vec<_>>(),
                })
            }
            "library.discover" => {
                // (searches and downloads: not under the lock)
                let mut l = lock(&self.library).clone();
                let ids = roblox::discover(&*self.http, &*self.assets, &mut l, text(a, "text")?, 20)?;
                let mut mine = lock(&self.library);
                ids.iter().filter_map(|i| l.get(*i)).cloned().for_each(|e| mine.merge(e));
                save_library(&self.dir, &self.base, &mine)?;
                json!({ "ids": ids })
            }
            // Reads an entry again, after a sign-in for example.
            "library.recheck" => {
                let id: u64 = arg(a, "id")?;
                let e = lock(&self.library).get(id).cloned().ok_or("not in the library")?;
                let found = roblox::inspect(&*self.assets, e);
                let mut l = lock(&self.library);
                let ok = found.iter().any(|e| e.access == reel_director::library::Access::Available);
                found.into_iter().for_each(|e| l.merge(e));
                save_library(&self.dir, &self.base, &l)?;
                json!({ "available": ok })
            }
            "library.import" => {
                let from = text(a, "path")?;
                let name: String = text(a, "name")?.chars().map(|c| if c.is_alphanumeric() || ".-_ ".contains(c) { c } else { '_' }).collect();
                let bytes = std::fs::read(from).map_err(|e| e.to_string())?;
                let kept = self.dir.join("clips").join(&name);
                let found = roblox::from_file(&kept.to_string_lossy(), &bytes)?;
                save(&kept, &bytes)?;
                let mut l = lock(&self.library);
                let ids: Vec<u64> = found.iter().map(|e| e.id).collect();
                found.into_iter().for_each(|e| l.merge(e));
                save_library(&self.dir, &self.base, &l)?;
                json!({ "ids": ids })
            }
            "library.favorite" => {
                let id: u64 = arg(a, "id")?;
                let mut l = lock(&self.library);
                if a["on"] == true { l.favorites.insert(id) } else { l.favorites.remove(&id) };
                save_library(&self.dir, &self.base, &l)?;
                Value::Null
            }
            "library.collect" => {
                let id: u64 = arg(a, "id")?;
                let name = text(a, "name")?.trim().to_string();
                if name.is_empty() {
                    return Err("a collection needs a name".into());
                }
                let mut l = lock(&self.library);
                let c = l.collections.entry(name.clone()).or_default();
                c.retain(|i| *i != id);
                if a["on"] == true {
                    c.push(id);
                }
                if c.is_empty() {
                    l.collections.remove(&name);
                }
                save_library(&self.dir, &self.base, &l)?;
                Value::Null
            }
            "thumbnails" => {
                let ids: Vec<u64> = arg(a, "ids")?;
                roblox::thumbnails(&*self.http, &ids)?.into_iter().map(|(id, url)| json!({ "id": id, "url": url })).collect()
            }

            // The engine
            "film.open" => {
                let l = lock(&self.library).clone();
                let (p, dir) = self.with(|o| Ok((o.project.clone(), o.id.clone()))).and_then(|(p, id)| Ok((p, self.folder(&id)?)))?;
                let c = compile::compile(&p, &l);
                if !c.problems.is_empty() {
                    return Err(c.problems.join("\n"));
                }
                if p.scenes.is_empty() {
                    return Err("there are no scenes yet".into());
                }
                let e = self.live_off()?;
                e.show(&p, &l, &dir, true)?;
                e.play(true);
                Value::Null
            }
            "clip.open" => {
                let id: u64 = arg(a, "id")?;
                let rig: Rig = arg(a, "rig")?;
                let avatar: Option<Avatar> = if a["avatar"].is_null() { None } else { Some(arg(a, "avatar")?) };
                let e = lock(&self.library).get(id).cloned().ok_or("not in the library")?;
                let looped = a["loop"].as_bool().unwrap_or(true);
                let bytes = place::preview(&e, rig, a["speed"].as_f64().unwrap_or(1.0) as f32, looped, avatar, serde_json::from_value(a["look"].clone()).unwrap_or_default(), &self.dir)?;
                self.live_off()?.open(&bytes)?;
                Value::Null
            }
            // An effect going off by itself, before it is in any film: `vfx`,
            // or `asset_id` and `effect`.
            "vfx.open" => {
                let v = self.studio(&Value::Null)?.effect(a, Some("try_vfx"))?;
                let one = Project { vfx: vec![v.clone()], ..Default::default() };
                let lost = reel_stage::supply_pictures(&one, &self.cache.join("heard"));
                self.live_off()?.open(&place::preview_vfx(&v)?)?;
                json!({ "name": v.name, "by": v.by, "once": v.burst, "seconds": v.seconds, "lost": lost })
            }
            "vfx.search" => vfx::search(a["text"].as_str().unwrap_or(""), a["kind"].as_str().unwrap_or(""), 400).into_iter().map(|e| e.brief()).collect(),
            // With their pictures, which the director's own tool leaves out.
            "textures.search" => json!(textures::search(&*self.http, a["text"].as_str().unwrap_or(""), 60)?),
            "engine.close" => {
                log::info!("reel: closed");
                self.live_off()?.close();
                Value::Null
            }

            // The live view: the film as it is being made, from anywhere
            "live.open" => {
                let e = self.engine()?;
                self.with(|_| Ok(()))?;
                lock(&e.view).on = true;
                self.live.tell(|w| w.on = true);
                e.play(true);
                Value::Null
            }
            "live.close" => {
                self.live_off()?;
                Value::Null
            }
            "live.list" => lock(&self.engine()?.view).list(),
            "live.touch" => {
                let e = self.engine()?;
                let (edit, scene, id, t) = {
                    let mut v = lock(&e.view);
                    let edit = v.touch(text(a, "phase")?, arg(a, "at")?, arg(a, "aspect")?);
                    (edit, v.scene().to_string(), v.selected().to_string(), v.time)
                };
                if let Some(edit) = edit {
                    if let Err(why) = self.by_hand(&scene, &id, t, &edit) {
                        lock(&e.view).put_back();
                        return Err(why);
                    }
                }
                Value::Null
            }
            "live.pan" => {
                lock(&self.engine()?.view).pan(arg(a, "by")?, arg(a, "zoom")?, arg(a, "aspect")?);
                Value::Null
            }
            "live.walk" => {
                lock(&self.engine()?.view).walk(arg(a, "to")?);
                Value::Null
            }
            "live.select" => {
                let mut v = lock(&self.engine()?.view);
                v.select(text(a, "id")?);
                if a["go"] == true {
                    v.focus(text(a, "id")?);
                }
                Value::Null
            }
            "live.scene" => {
                lock(&self.engine()?.view).enter(text(a, "id")?);
                Value::Null
            }
            "live.seek" => {
                lock(&self.engine()?.view).seek(arg(a, "time")?);
                Value::Null
            }
            "live.set" => {
                let mut v = lock(&self.engine()?.view);
                v.film = a["film"].as_bool().unwrap_or(v.film);
                v.follow = a["follow"].as_bool().unwrap_or(v.follow);
                v.snap = a["snap"].as_bool().unwrap_or(v.snap);
                v.grid = a["grid"].as_f64().map_or(v.grid, |g| g.clamp(0.0, 50.0) as f32);
                v.angle = a["angle"].as_f64().map_or(v.angle, |g| g.clamp(0.0, 180.0) as f32);
                if !a["tool"].is_null() {
                    v.tool = arg(a, "tool")?;
                }
                Value::Null
            }
            // Something new, where the user is looking.
            "live.insert" => {
                let (scene, at, t) = {
                    let v = lock(&self.engine()?.view);
                    (v.scene().to_string(), v.spot(), v.time)
                };
                if scene == compile::LINEUP {
                    return Err("there is no scene yet to put it in".into());
                }
                let l = lock(&self.library).clone();
                let id = self.user(|p| view::insert(p, &l, &scene, text(a, "what")?, at, t))?;
                self.live.tell(|w| w.select = Some(id.clone()));
                id.into()
            }
            // The scene itself: its hour, mood, place and length.
            "live.stage" => {
                let scene = lock(&self.engine()?.view).scene().to_string();
                let l = lock(&self.library).clone();
                self.user(|p| view::stage(p, &l, &scene, a))?;
                Value::Null
            }
            "live.edit" => {
                let e = self.engine()?;
                let edit: view::Edit = arg(a, "edit")?;
                let (scene, id, t) = {
                    let v = lock(&e.view);
                    // (a field left by choosing something else is still about what it was)
                    (v.scene().to_string(), a["id"].as_str().map_or_else(|| v.selected().to_string(), String::from), v.time)
                };
                self.by_hand(&scene, &id, t, &edit)?;
                Value::Null
            }
            "play" => {
                self.engine()?.play(a["on"] == true);
                Value::Null
            }
            "seek" => {
                self.engine()?.seek(arg(a, "time")?);
                Value::Null
            }
            "rate" => {
                self.engine()?.rate(arg(a, "rate")?);
                Value::Null
            }
            "orbit" => {
                self.engine()?.orbit(arg(a, "degrees")?);
                Value::Null
            }
            "zoom" => {
                self.engine()?.zoom(arg(a, "zoom")?);
                Value::Null
            }
            "sign_in" => {
                self.engine()?;
                self.sign_in(Kept { pending: signin::begin(&*self.http)?, began: seconds(), session: None })?;
                Value::Null
            }
            "sign_in.cancel" => {
                let mut s = lock(&self.sign);
                *s = Signing { turn: s.turn + 1, ..Default::default() };
                let _ = std::fs::remove_file(self.dir.join("signin.json"));
                Value::Null
            }
            "sign_out" => {
                self.engine()?.sign_out();
                Value::Null
            }

            // Export
            "export.start" => {
                self.idle()?;
                let l = lock(&self.library).clone();
                let (p, dir) = self.with(|o| Ok((o.project.clone(), o.id.clone()))).and_then(|(p, id)| Ok((p, self.folder(&id)?)))?;
                // As the film was made, unless something else is asked for.
                let size = a["resolution"].as_u64().map_or(p.frame.size(), |r| p.frame.at(r as u32));
                let fps = a["fps"].as_u64().map_or(p.frame.fps, |f| f as u32).clamp(1, 60);
                let b = place::build(&p, &l, &dir)?;
                if !b.compiled.problems.is_empty() {
                    return Err(b.compiled.problems.join("\n"));
                }
                reel_stage::supply(&b.compiled, &dir);
                reel_stage::supply_pictures(&p, &dir);
                let (sound, lost) = mix::mix(&b.compiled, |u| mix::fetch(&dir, u));
                let pcm = self.cache.join("export.pcm");
                save(&pcm, &mix::pcm(&sound))?;
                self.live_off()?.export_start(b.bytes, size, fps)?;
                json!({ "size": size, "fps": fps, "frames": (p.duration() * fps as f32) as u32, "pcm": pcm, "rate": mix::RATE, "silent": lost })
            }
            "export.end" => {
                self.engine()?.export_end();
                let _ = std::fs::remove_file(self.cache.join("export.pcm"));
                Value::Null
            }

            // The director
            "direct" => {
                self.direct(text(a, "story")?, &a["keys"], a["mcp_token"].as_str().unwrap_or(""), a["phone"] == true)?;
                Value::Null
            }
            "helper.stop" => {
                let id: u32 = arg(a, "id")?;
                lock(&self.run.helpers).iter_mut().filter(|h| h.id == id).for_each(|h| h.stop = true);
                self.run.answered.notify_all();
                Value::Null
            }
            "direct.stop" => {
                self.run.stop.store(true, Ordering::SeqCst);
                self.run.answered.notify_all();
                Value::Null
            }
            "direct.answer" => {
                lock(&self.run.ask).answer = Some(a["allow"] == true);
                self.run.answered.notify_all();
                Value::Null
            }
            "models" => {
                let s = lock(&self.settings).clone();
                let id = a["provider"].as_str().filter(|p| !p.is_empty()).unwrap_or(&s.provider);
                agent::models(&*self.http, &s.config(id, "", &Value::Null)?.url)?.into_iter().filter_map(|m| m["id"].as_str().map(|s| json!(s))).collect()
            }
            "settings" => {
                let s = lock(&self.settings);
                json!({ "settings": *s, "services": s.services() })
            }
            "settings.put" => {
                let mut s: Settings = arg(a, "settings")?;
                s.permissions.complete();
                for p in &s.providers {
                    if p.name.trim().is_empty() || p.id.is_empty() || agent::PROVIDERS.iter().any(|q| q.0 == p.id) {
                        return Err("a provider needs a name of its own".into());
                    }
                    if !["https://", "http://127.0.0.1", "http://localhost"].iter().any(|h| p.url.starts_with(h)) {
                        return Err(format!("the address of {} must start with https:// so your key is sent safely", p.name));
                    }
                }
                save(&self.dir.join("settings.json"), &serde_json::to_vec_pretty(&s).unwrap())?;
                *lock(&self.settings) = s;
                Value::Null
            }
            other => return Err(format!("no call '{other}'")),
        })
    }

    fn direct(&self, story: &str, keys: &Value, mcp_token: &str, phone: bool) -> Result<(), String> {
        let mut st = self.studio(keys)?;
        st.phone = self.phone.clone().filter(|_| phone);
        let s = lock(&self.settings).clone();
        let mut cfg = s.config(&s.provider, &s.model, keys)?;
        if s.helpers.on {
            let or = |own: &str, else_: &str| if own.is_empty() { else_.to_string() } else { own.to_string() };
            let (provider, model) = (or(&s.helpers.provider, &s.provider), or(&s.helpers.model, &s.model));
            let config = s.config(&provider, &model, keys)?;
            if config.key.is_empty() && !config.url.starts_with("http://") && !cfg.key.is_empty() {
                return Err(format!("Add your {} API key in Settings, or let the helpers use the director's model.", config.service));
            }
            cfg.helpers = Some(agent::Helpers { config: Box::new(config), act: s.helpers.act, at_once: s.helpers.at_once.clamp(1, 6) });
        }
        if self.run.on.swap(true, Ordering::SeqCst) {
            return Err("the director is already at work".into());
        }
        let run = self.run.clone();
        run.stop.store(false, Ordering::SeqCst);
        {
            let mut log = lock(&run.log);
            cfg.earlier = log.iter().filter(|l| l["event"] == "asked").skip(1).filter_map(|l| l["text"].as_str().map(String::from)).collect();
            log.push(json!({ "event": "asked", "text": story, "agent": 0 }));
        }
        lock(&run.helpers).clear();
        lock(&run.plan).clear();
        *lock(&run.ask) = Ask::default();
        st.permissions = s.permissions.clone();
        let asked = run.clone();
        st.approve = Some(Arc::new(move |agent, tool, args| {
            let _turn = lock(&asked.asking);
            let mut a = lock(&asked.ask);
            *a = Ask { question: Some(json!({ "tool": tool, "args": args, "agent": agent })), answer: None };
            while a.answer.is_none() && asked.goes_on(agent) {
                // (now and then, in case the stop came just before)
                a = asked.answered.wait_timeout(a, std::time::Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0;
            }
            a.question = None;
            a.answer.take().unwrap_or(false)
        }));
        // The open project is the film everybody works on: the director, its
        // helpers and the user, who sees each step as it happens.
        let (open, dir, live) = (self.open.clone(), self.dir.clone(), self.live.clone());
        st.shared = Some(Arc::new(move |f| {
            if let Some(o) = lock(&open).as_mut() {
                let before = o.project.clone();
                f(&mut o.project);
                if o.project != before {
                    let _ = save_project(&dir, o);
                    live.tell(|_| ());
                }
            }
        }));
        let rustudio = (!s.mcp_url.is_empty()).then(|| mcp::Rustudio { url: s.mcp_url, token: mcp_token.into() });
        let story = story.to_string();
        let (dir, library, base, live) = (self.dir.clone(), self.library.clone(), self.base.clone(), self.live.clone());
        let folder = st.dir.clone();
        let _ = save_chat(&folder, &lock(&run.log));
        std::thread::Builder::new()
            .name("reel-director".into())
            .stack_size(8 << 20)
            .spawn(move || {
                let note = |v: Value| lock(&run.log).push(v);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    // What each agent has under way, for the camera to follow.
                    let doing: Mutex<HashMap<u32, (String, String)>> = Mutex::default();
                    let kept = Mutex::new(std::time::Instant::now());
                    agent::direct(&cfg, &mut st, rustudio.as_ref(), &story, &|agent, e| {
                        match &e {
                            agent::Event::Calls { tool, args } => {
                                let mut d = lock(&doing);
                                d.remove(&agent);
                                d.extend(subject(tool, args).map(|s| (agent, s)));
                            }
                            agent::Event::Answered { ok: true, .. } => {
                                if let Some(s) = lock(&doing).remove(&agent) {
                                    live.tell(|w| w.attend = Some(s));
                                }
                            }
                            _ => {}
                        }
                        let on = run.hear(agent, &e);
                        // (now and then, for when the phone ends the app)
                        let mut kept = lock(&kept);
                        if kept.elapsed().as_secs() >= 4 {
                            *kept = std::time::Instant::now();
                            let _ = save_chat(&folder, &lock(&run.log));
                        }
                        on
                    })
                }))
                .unwrap_or_else(|_| Err("the director crashed".into()));
                if let Err(e) = &r {
                    note(json!({ "event": "failed", "why": e }));
                }
                let mut l = lock(&library);
                st.library.entries.into_iter().filter(|e| !base.contains(&e.id)).for_each(|e| l.merge(e));
                let _ = save_library(&dir, &base, &l);
                drop(l);
                let _ = save_chat(&folder, &lock(&run.log));
                run.on.store(false, Ordering::SeqCst);
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// An encoder's planes, wherever it wants them.
pub struct Planes<'a> {
    pub y: &'a mut [u8],
    pub y_row: usize,
    pub u: &'a mut [u8],
    pub v: &'a mut [u8],
    pub uv_row: usize,
    pub uv_step: usize,
}

/// RGBA to BT.709 limited-range 4:2:0.
pub fn yuv(rgba: &[u8], [w, h]: [usize; 2], p: Planes) -> Result<(), String> {
    let (cw, ch) = (w / 2, h / 2);
    let uv_len = (ch.max(1) - 1) * p.uv_row + (cw.max(1) - 1) * p.uv_step + 1;
    if rgba.len() < w * h * 4 || p.y.len() < (h.max(1) - 1) * p.y_row + w || p.u.len() < uv_len || p.v.len() < uv_len {
        return Err("the video encoder's buffer is too small".into());
    }
    for y in 0..h {
        let (src, dst) = (&rgba[y * w * 4..][..w * 4], &mut p.y[y * p.y_row..][..w]);
        for (s, d) in src.chunks_exact(4).zip(dst) {
            let (r, g, b) = (s[0] as i32, s[1] as i32, s[2] as i32);
            *d = (16 + ((11966 * r + 40254 * g + 4064 * b + 32768) >> 16)) as u8;
        }
    }
    for cy in 0..ch {
        for cx in 0..cw {
            let mut c = [0i32; 3];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let s = &rgba[((cy * 2 + dy) * w + cx * 2 + dx) * 4..];
                (0..3).for_each(|i| c[i] += s[i] as i32);
            }
            let [r, g, b] = c;
            let at = cy * p.uv_row + cx * p.uv_step;
            p.u[at] = (128 + ((-6596 * r - 22189 * g + 28784 * b + 131072) >> 18)) as u8;
            p.v[at] = (128 + ((28784 * r - 26145 * g - 2639 * b + 131072) >> 18)) as u8;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reel_director::net::Response;

    struct Fake;
    impl Http for Fake {
        fn get(&self, _: &str) -> Result<Response, String> {
            Err("offline".into())
        }
        /// NIM: asks for a script to be run, then hands over.
        fn post(&self, _: &str, _: &[(&str, &str)], body: &Value) -> Result<Response, String> {
            let turns = body["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "assistant").count();
            let call = |name: &str, args: Value| json!({ "choices": [{ "message": { "role": "assistant", "content": null, "tool_calls": [{ "id": "1", "type": "function", "function": { "name": name, "arguments": args.to_string() } }] } }] });
            let v = match turns {
                0 => call("set_title", json!({ "title": "Renamed" })),
                1 => call("run_luau", json!({ "code": "return 1" })),
                _ => call("finish", json!({})),
            };
            Ok(Response { status: 200, body: v.to_string().into_bytes(), ..Default::default() })
        }
    }
    impl Assets for Fake {
        fn fetch(&self, _: u64) -> Result<Arc<Vec<u8>>, String> {
            Err("offline".into())
        }
    }

    fn app(name: &str) -> App {
        let dir = std::env::temp_dir().join(format!("reel-app-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = App::new(dir.clone(), dir.join("cache"), Arc::new(Fake), Arc::new(Fake), None).unwrap();
        save_project(&dir, &Open { id: "test-film".into(), project: serde_json::from_str(include_str!("../../../tools/test-film.json")).unwrap() }).unwrap();
        a
    }

    #[test]
    fn what_came_with_an_older_version_goes() {
        let a = app("older");
        assert_eq!(a.call("settings", &json!({})).unwrap()["settings"]["look"]["palette"], "BLUE");
        let film = |ids: &[&str]| json!({ "title": "The Empty Seat", "scenes": ids.iter().map(|i| json!({ "id": i })).collect::<Vec<_>>() }).to_string();
        let demo = a.dir.join("projects/the-empty-seat");
        let again = || App::new(a.dir.clone(), a.cache.clone(), Arc::new(Fake), Arc::new(Fake), None).unwrap();
        let old = r#"{"look":{"theme":"dark","palette":"FOREST","wavy":true}}"#;
        for (settings, ids, stays) in [(old, &["arrival", "laughter", "night", "show", "friends"][..], false), (old, &["mine"][..], true), (r#"{"since":5,"look":{"palette":"FOREST"}}"#, &["arrival", "laughter", "night", "show", "friends"][..], true)] {
            std::fs::create_dir_all(&demo).unwrap();
            std::fs::write(demo.join("project.json"), film(ids)).unwrap();
            std::fs::write(a.dir.join("settings.json"), settings).unwrap();
            let look = again().call("settings", &json!({})).unwrap()["settings"]["look"].clone();
            assert_eq!((demo.exists(), look["palette"] == "FOREST"), (stays, settings != old), "{settings} {ids:?}");
        }
        std::fs::remove_dir_all(&a.dir).unwrap();
    }

    #[test]
    fn a_film_plays_and_is_kept() {
        let a = app("demo");
        let list = a.call("projects", &json!({})).unwrap();
        assert_eq!(list[0]["scenes"], 2);
        let p = a.call("project.open", &json!({ "id": list[0]["id"] })).unwrap();
        assert_eq!(p["timeline"]["problems"], json!([]));
        assert_eq!(p["timeline"]["scenes"].as_array().unwrap().len(), 2);
        // an edit survives a restart
        let mut edited = p["project"].clone();
        edited["scenes"][0]["duration"] = json!(16.0);
        a.call("project.put", &json!({ "project": edited })).unwrap();
        let b = App::new(a.dir.clone(), a.cache.clone(), Arc::new(Fake), Arc::new(Fake), None).unwrap();
        assert_eq!(b.call("project.open", &json!({ "id": list[0]["id"] })).unwrap()["project"]["scenes"][0]["duration"], 16.0);
        assert!(b.call("project.open", &json!({ "id": "../../etc" })).is_err());
        std::fs::remove_dir_all(&a.dir).unwrap();
    }

    #[test]
    fn favourites_and_collections_are_kept() {
        let a = app("lib");
        a.call("library.favorite", &json!({ "id": 10714350889u64, "on": true })).unwrap();
        a.call("library.collect", &json!({ "id": 10714350889u64, "name": "bullies", "on": true })).unwrap();
        let b = App::new(a.dir.clone(), a.cache.clone(), Arc::new(Fake), Arc::new(Fake), None).unwrap();
        let r = b.call("library.search", &json!({ "query": { "favorites": true } })).unwrap();
        assert_eq!(r["results"][0]["name"], "Haha");
        assert_eq!(r["results"][0]["collections"], json!(["bullies"]));
        let r = b.call("library.search", &json!({ "query": { "text": "laughing", "rig": "R6", "available": true } })).unwrap();
        assert!(r["results"].as_array().unwrap().iter().any(|e| e["id"] == 129423131));
        std::fs::remove_dir_all(&a.dir).unwrap();
    }

    #[test]
    fn a_director_run_asks_first_and_reports() {
        let a = app("direct");
        a.call("project.open", &json!({ "id": "test-film" })).unwrap();
        a.call("direct", &json!({ "story": "A story", "keys": { "nvidia": "k" } })).unwrap();
        assert!(a.call("project.put", &json!({ "project": {} })).is_err());
        // the user changes something meanwhile, and it stays
        let was = a.call("project", &json!({})).unwrap()["project"].clone();
        let mut mine = was.clone();
        mine["scenes"][0]["duration"] = json!(17.0);
        a.call("project.put", &json!({ "base": was, "project": mine })).unwrap();
        let mut asked = false;
        for _ in 0..500 {
            let s = a.call("state", &json!({})).unwrap();
            if s["ask"].is_object() {
                assert_eq!(s["ask"]["tool"], "run_luau");
                asked = true;
                a.call("direct.answer", &json!({ "allow": false })).unwrap();
            }
            if s["directing"] == false {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let s = a.call("state", &json!({ "from": 0 })).unwrap();
        assert!(asked && s["directing"] == false, "{s}");
        assert!(s["log"].to_string().contains("didn't allow run_luau"), "{s}");
        assert_eq!(s["log"].as_array().unwrap().last().unwrap()["event"], "done");
        let p = a.call("project", &json!({})).unwrap();
        assert_eq!((&p["project"]["title"], &p["project"]["scenes"][0]["duration"]), (&json!("Renamed"), &json!(17.0)));
        // taking the user's change back leaves the director's
        let p = a.call("undo", &json!({})).unwrap();
        assert_eq!((&p["project"]["title"], &p["project"]["scenes"][0]["duration"]), (&json!("Renamed"), &was["scenes"][0]["duration"]));
        assert_eq!(a.call("redo", &json!({})).unwrap()["project"]["scenes"][0]["duration"], 17.0);
        assert_eq!(a.call("state", &json!({})).unwrap()["undo"], 1);
        // the conversation is still there the next time
        let b = App::new(a.dir.clone(), a.cache.clone(), Arc::new(Fake), Arc::new(Fake), None).unwrap();
        b.call("project.open", &json!({ "id": "test-film" })).unwrap();
        let again = b.call("state", &json!({ "from": 0 })).unwrap()["log"].clone();
        assert_eq!((&again[0]["event"], &again[0]["text"], again.as_array().unwrap().len()), (&json!("asked"), &json!("A story"), s["log"].as_array().unwrap().len()));
        std::fs::remove_dir_all(&a.dir).unwrap();
    }

    #[test]
    fn what_the_phone_ended_can_go_on() {
        let a = app("ended");
        a.call("project.open", &json!({ "id": "test-film" })).unwrap();
        let chat = a.folder("test-film").unwrap().join("chat.json");
        save(&chat, br#"[{"event":"asked","text":"A story","agent":0},{"event":"calls","tool":"check","args":{},"agent":0}]"#).unwrap();
        std::fs::write(a.dir.join("settings.json"), r#"{"permissions":{"luau":"deny"}}"#).unwrap();
        let b = App::new(a.dir.clone(), a.cache.clone(), Arc::new(Fake), Arc::new(Fake), None).unwrap();
        b.call("project.open", &json!({ "id": "test-film" })).unwrap();
        assert_eq!(b.call("state", &json!({ "from": 0 })).unwrap()["log"][2]["event"], "failed");
        // settings from before there was a web or a phone to ask about
        let p = b.call("settings", &json!({})).unwrap()["settings"]["permissions"].clone();
        assert_eq!((&p["luau"], &p["web"], &p["phone"]), (&json!("deny"), &json!("allow"), &json!("ask")));
        std::fs::remove_dir_all(&a.dir).unwrap();
    }

    #[test]
    fn a_sound_is_heard_before_it_is_chosen() {
        let a = app("heard");
        let f = a.call("sounds.file", &json!({ "key": "chime" })).unwrap();
        assert!(std::fs::read(f.as_str().unwrap()).unwrap().starts_with(b"RIFF"));
        assert!(a.call("sounds.file", &json!({ "key": "../chime" })).is_err());
        assert!(a.call("voices", &json!({ "keys": {} })).unwrap_err().contains("NVIDIA"));
        std::fs::remove_dir_all(&a.dir).unwrap();
    }

    #[test]
    fn colours() {
        let mut out = [vec![0u8; 8], vec![0u8; 8], vec![0u8; 8]];
        let px = |c: [u8; 3]| [c[0], c[1], c[2], 255].repeat(4);
        let mut go = |c| {
            let [y, u, v] = &mut out;
            yuv(&px(c), [2, 2], Planes { y, y_row: 4, u, v, uv_row: 4, uv_step: 2 }).unwrap();
            [y[0], u[0], v[0]]
        };
        assert_eq!(go([255, 255, 255]), [235, 128, 128]);
        assert_eq!(go([0, 0, 0]), [16, 128, 128]);
        let red = go([255, 0, 0]);
        assert!(red[2] > 235 && red[1] < 110, "{red:?}");
    }
}
