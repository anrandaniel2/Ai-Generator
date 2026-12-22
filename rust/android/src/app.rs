//! Projects on disk, the user's library, director runs and the engine behind
//! one function, `App::call`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use reel_director::{
    agent, compile,
    library::{Library, Query, CATEGORIES},
    mcp,
    model::{Avatar, Project, Rig},
    net::{Assets, Http, Web},
    place, roblox, sets,
    tools::{Engine as _, Permissions, Studio},
    validate,
};
use reel_stage::{engine, mix, Engine, EngineAssets};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

const BASE: &[u8] = include_bytes!("../../../library/library.json");
const DEMO: &str = include_str!("../../../library/demo.json");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    url: String,
    model: String,
    vision: bool,
    permissions: Permissions,
    /// A Rustudio editor's MCP server, when the user runs one.
    mcp_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        let c = agent::Config::default();
        Settings { url: c.url, model: c.model, vision: c.vision, permissions: Permissions::default(), mcp_url: String::new() }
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
    let names: serde_json::Map<String, Value> = c.clips.iter().filter_map(|id| Some((id.to_string(), p.animation(*id).or_else(|| l.get(*id))?.name.clone().into()))).collect();
    json!({ "names": names, "scenes": c.scenes, "length": p.duration(), "problems": r.problems, "notes": r.notes })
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
        let settings = std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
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
        };
        if !app.dir.join("projects").exists() {
            let project = serde_json::from_str(DEMO).map_err(|e| e.to_string())?;
            save_project(&app.dir, &Open { id: "the-empty-seat".into(), project })?;
        }
        Ok(app)
    }

    pub fn start(dir: PathBuf, cache: PathBuf) -> Result<App, String> {
        let engine = Engine::start(engine::Options { scratch: cache.join("reel"), account: true, size: [1280, 720] });
        App::new(dir, cache, Arc::new(Web::default()), Arc::new(EngineAssets), Some(engine))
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

    fn idle(&self) -> Result<(), String> {
        if self.run.on.load(Ordering::SeqCst) { Err("the director is working on this film; stop it first".into()) } else { Ok(()) }
    }

    /// A studio on the open project; what it changes comes back with `keep`.
    fn studio(&self) -> Result<Studio, String> {
        let (id, project) = self.with(|o| Ok((o.id.clone(), o.project.clone())))?;
        let mut st = Studio::new(project, lock(&self.library).clone(), self.folder(&id)?, self.http.clone(), self.assets.clone());
        st.engine = self.engine.clone().map(|e| Arc::new(e) as Arc<dyn reel_director::tools::Engine>);
        Ok(st)
    }

    fn keep(&self, st: Studio) -> Result<(), String> {
        self.with(|o| {
            o.project = st.project;
            save_project(&self.dir, o)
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
                    "engine": self.engine.as_ref().map(|e| e.state()),
                    "directing": self.run.on.load(Ordering::SeqCst),
                    "log": log.get(from.min(log.len())..),
                    "ask": lock(&self.run.ask).question,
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
                *lock(&self.open) = Some(o);
                json!({ "id": id })
            }
            "project.open" => {
                let id = text(a, "id")?;
                if lock(&self.open).as_ref().is_none_or(|o| o.id != id) {
                    self.idle()?;
                    let f = self.folder(id)?.join("project.json");
                    let project = std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())).map_err(|e| format!("{}: {e}", f.display()))?;
                    *lock(&self.open) = Some(Open { id: id.into(), project });
                    lock(&self.run.log).clear();
                }
                self.call("project", &Value::Null)?
            }
            "project" => {
                let l = lock(&self.library);
                self.with(|o| Ok(json!({ "id": o.id, "project": o.project, "timeline": timeline(&o.project, &l) })))?
            }
            "project.put" => {
                self.idle()?;
                let project: Project = arg(a, "project")?;
                let mut st = self.studio()?;
                st.project = project;
                st.adopt_animations();
                self.keep(st)?;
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
                self.idle()?;
                let mut st = self.studio()?;
                // The user's own tap is the permission.
                st.permissions.0.values_mut().for_each(|p| *p = reel_director::tools::Permission::Allow);
                let r = st.call(text(a, "name")?, &a["args"])?;
                self.keep(st)?;
                r.value
            }
            "project.import" => {
                self.idle()?;
                let bytes = std::fs::read(text(a, "path")?).map_err(|e| e.to_string())?;
                let mut st = self.studio()?;
                let name = text(a, "name")?;
                let stem = name.rsplit_once('.').map_or(name, |n| n.0);
                let first = slug(stem);
                let id = (1..).map(|n| if n == 1 { first.clone() } else { format!("{first}-{n}") }).find(|i| !st.project.models.iter().any(|m| &m.id == i)).unwrap();
                let m = json!(st.import(&id, stem, 0, &bytes)?);
                self.keep(st)?;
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
                "environments": sets::IDS.iter().filter_map(|i| sets::build(i)).map(|s| json!({
                    "id": s.id, "name": s.name, "about": s.about,
                    "marks": s.marks.iter().map(|m| json!({ "name": m.name, "note": m.note, "seat": m.seat.is_some() })).collect::<Vec<_>>()
                })).collect::<Vec<_>>(),
                "effects": compile::EFFECTS, "moods": compile::MOODS, "transitions": compile::TRANSITIONS,
                "categories": CATEGORIES.iter().map(|c| c.0).collect::<Vec<_>>(),
                "sounds": lock(&self.library).sounds, "wardrobe": lock(&self.library).wardrobe,
            }),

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
                let b = place::build(&p, &l, &dir)?;
                if !b.compiled.problems.is_empty() {
                    return Err(b.compiled.problems.join("\n"));
                }
                self.engine()?.open(&b.bytes)?;
                Value::Null
            }
            "clip.open" => {
                let id: u64 = arg(a, "id")?;
                let rig: Rig = arg(a, "rig")?;
                let avatar: Option<Avatar> = if a["avatar"].is_null() { None } else { Some(arg(a, "avatar")?) };
                let e = lock(&self.library).get(id).cloned().ok_or("not in the library")?;
                let looped = a["loop"].as_bool().unwrap_or(true);
                let bytes = place::preview(&e, rig, a["speed"].as_f64().unwrap_or(1.0) as f32, looped, avatar, &self.dir)?;
                self.engine()?.open(&bytes)?;
                Value::Null
            }
            "engine.close" => {
                self.engine()?.close();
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
                self.engine()?.sign_in();
                Value::Null
            }
            "sign_in.cancel" => {
                self.engine()?.cancel_sign_in();
                Value::Null
            }
            "sign_out" => {
                self.engine()?.sign_out();
                Value::Null
            }

            // Export
            "export.start" => {
                self.idle()?;
                let size: [u32; 2] = arg(a, "size")?;
                let fps: u32 = arg(a, "fps")?;
                let l = lock(&self.library).clone();
                let (p, dir) = self.with(|o| Ok((o.project.clone(), o.id.clone()))).and_then(|(p, id)| Ok((p, self.folder(&id)?)))?;
                let b = place::build(&p, &l, &dir)?;
                if !b.compiled.problems.is_empty() {
                    return Err(b.compiled.problems.join("\n"));
                }
                let (sound, lost) = mix::mix(&b.compiled, mix::fetch);
                let pcm = self.cache.join("export.pcm");
                save(&pcm, &mix::pcm(&sound))?;
                self.engine()?.export_start(b.bytes, size, fps)?;
                json!({ "frames": (p.duration() * fps as f32) as u32, "pcm": pcm, "rate": mix::RATE, "silent": lost })
            }
            "export.end" => {
                self.engine()?.export_end();
                let _ = std::fs::remove_file(self.cache.join("export.pcm"));
                Value::Null
            }

            // The director
            "direct" => {
                self.direct(text(a, "story")?, text(a, "key")?, a["mcp_token"].as_str().unwrap_or(""))?;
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
                let url = lock(&self.settings).url.clone();
                agent::models(&*self.http, &url)?.into_iter().filter_map(|m| m["id"].as_str().map(|s| json!(s))).collect()
            }
            "settings" => json!(*lock(&self.settings)),
            "settings.put" => {
                let s: Settings = arg(a, "settings")?;
                if !s.url.starts_with("https://") && !s.url.starts_with("http://127.0.0.1") && !s.url.starts_with("http://localhost") {
                    return Err("the NIM address must start with https:// so your key is sent safely".into());
                }
                save(&self.dir.join("settings.json"), &serde_json::to_vec_pretty(&s).unwrap())?;
                *lock(&self.settings) = s;
                Value::Null
            }
            other => return Err(format!("no call '{other}'")),
        })
    }

    fn direct(&self, story: &str, key: &str, mcp_token: &str) -> Result<(), String> {
        let mut st = self.studio()?;
        if self.run.on.swap(true, Ordering::SeqCst) {
            return Err("the director is already at work".into());
        }
        let s = lock(&self.settings).clone();
        let run = self.run.clone();
        run.stop.store(false, Ordering::SeqCst);
        lock(&run.log).clear();
        *lock(&run.ask) = Ask::default();
        st.permissions = s.permissions.clone();
        let asked = run.clone();
        st.approve = Some(Box::new(move |tool, args| {
            let mut a = lock(&asked.ask);
            *a = Ask { question: Some(json!({ "tool": tool, "args": args })), answer: None };
            while a.answer.is_none() && !asked.stop.load(Ordering::SeqCst) {
                a = asked.answered.wait(a).unwrap_or_else(|e| e.into_inner());
            }
            a.question = None;
            a.answer.take().unwrap_or(false)
        }));
        // The app shows scenes as they are written.
        let (open, dir) = (self.open.clone(), self.dir.clone());
        st.changed = Some(Box::new(move |p| {
            if let Some(o) = lock(&open).as_mut() {
                o.project = p.clone();
                let _ = save_project(&dir, o);
            }
        }));
        let cfg = agent::Config { url: s.url, key: key.trim().into(), model: s.model, vision: s.vision, ..Default::default() };
        let rustudio = (!s.mcp_url.is_empty()).then(|| mcp::Rustudio { url: s.mcp_url, token: mcp_token.into() });
        let story = story.to_string();
        let (open, dir, library, base) = (self.open.clone(), self.dir.clone(), self.library.clone(), self.base.clone());
        std::thread::Builder::new()
            .name("reel-director".into())
            .stack_size(8 << 20)
            .spawn(move || {
                let note = |v: Value| lock(&run.log).push(v);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    agent::direct(&cfg, &mut st, rustudio.as_ref(), &story, &mut |e| {
                        note(json!(e));
                        !run.stop.load(Ordering::SeqCst)
                    })
                }))
                .unwrap_or_else(|_| Err("the director crashed".into()));
                if let Err(e) = &r {
                    note(json!({ "event": "failed", "why": e }));
                }
                if let Some(o) = lock(&open).as_mut() {
                    o.project = st.project;
                    if let Err(e) = save_project(&dir, o) {
                        note(json!({ "event": "failed", "why": e }));
                    }
                }
                let mut l = lock(&library);
                st.library.entries.into_iter().filter(|e| !base.contains(&e.id)).for_each(|e| l.merge(e));
                let _ = save_library(&dir, &base, &l);
                drop(l);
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
            Ok(Response { status: 200, body: v.to_string().into_bytes() })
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
        App::new(dir.clone(), dir.join("cache"), Arc::new(Fake), Arc::new(Fake), None).unwrap()
    }

    #[test]
    fn the_demo_is_there_and_plays() {
        let a = app("demo");
        let list = a.call("projects", &json!({})).unwrap();
        assert_eq!(list[0]["scenes"], 5);
        let p = a.call("project.open", &json!({ "id": list[0]["id"] })).unwrap();
        assert_eq!(p["timeline"]["problems"], json!([]));
        assert_eq!(p["timeline"]["scenes"].as_array().unwrap().len(), 5);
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
        a.call("project.open", &json!({ "id": "the-empty-seat" })).unwrap();
        a.call("direct", &json!({ "story": "A story", "key": "k" })).unwrap();
        assert!(a.call("project.put", &json!({ "project": {} })).is_err());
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
        assert_eq!(a.call("project", &json!({})).unwrap()["project"]["title"], "Renamed");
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
