//! A stage on its own thread, driven by messages: the app's preview window,
//! the director's previews and the exporter share it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui_wgpu::wgpu::SurfaceTarget;
use reel_director::{
    library::Library,
    live::{self, Show, Update},
    model::Project,
    view::{Nudge, View},
};
use rustudio_engine::runtime::Side;
use rustudio_player::account::SessionState;
use serde::Serialize;
use serde_json::Value;

use crate::stage::Stage;

type Reply<T> = Sender<Result<T, String>>;

enum Cmd {
    Attach(SurfaceTarget<'static>, [u32; 2], Reply<()>),
    Detach(Reply<()>),
    Open(Vec<u8>, Reply<()>),
    Close,
    Set(&'static str, String),
    Luau(String, Reply<Value>),
    /// Sends a change to the running film; answers when it is on show, or
    /// right away when nobody waits for that.
    Change(Update, bool, Reply<()>),
    Capture(f32, [u32; 2], String, Reply<(Vec<u8>, Value)>),
    Picture(Reply<Vec<u8>>),
    ExportStart(Vec<u8>, [u32; 2], u32, Reply<()>),
    ExportFrame(u32, Reply<Vec<u8>>),
    ExportEnd,
    Session(String, Reply<()>),
    SignOut,
}

/// What the app shows about the engine, refreshed every frame.
#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    /// `starting`, `installing`, `idle`, `loading`, `ready`, `exporting`, `failed`.
    pub phase: String,
    pub note: String,
    pub gpu: String,
    pub fps: f32,
    pub time: f32,
    pub length: f32,
    pub playing: bool,
    pub scene: String,
    /// Animation IDs that didn't load.
    pub missing: String,
    pub error: String,
    pub account: Account,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Account {
    pub signed_in: bool,
    pub name: String,
    pub note: String,
}

#[derive(Clone)]
pub struct Engine {
    tx: Arc<Mutex<Sender<Cmd>>>,
    state: Arc<Mutex<State>>,
    /// What the running film has been told.
    show: Arc<Mutex<Show>>,
    pub view: Arc<Mutex<View>>,
}

pub struct Options {
    pub scratch: PathBuf,
    /// Look for a saved Roblox session at the start.
    pub account: bool,
    pub size: [u32; 2],
}

impl Engine {
    pub fn start(opts: Options) -> Engine {
        let (tx, rx) = channel();
        let state = Arc::new(Mutex::new(State { phase: "starting".into(), ..Default::default() }));
        let shared = state.clone();
        let view = Arc::new(Mutex::new(View::default()));
        let eye = view.clone();
        std::thread::Builder::new()
            .name("reel-engine".into())
            // Luau and the decoders were written for a main thread's stack.
            .stack_size(32 << 20)
            .spawn(move || run(opts, rx, shared, eye))
            .expect("engine thread");
        Engine { tx: Arc::new(Mutex::new(tx)), state, show: Default::default(), view }
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn send(&self, c: Cmd) {
        let _ = self.tx.lock().unwrap().send(c);
    }

    fn ask<T>(&self, make: impl FnOnce(Reply<T>) -> Cmd) -> Result<T, String> {
        let (tx, rx) = channel();
        self.send(make(tx));
        rx.recv().map_err(|_| {
            let s = self.state();
            if s.error.is_empty() { "the engine has stopped".to_string() } else { s.error }
        })?
    }

    pub fn attach(&self, to: SurfaceTarget<'static>, size: [u32; 2]) -> Result<(), String> {
        self.ask(|r| Cmd::Attach(to, size, r))
    }
    /// Returns once the window is no longer used.
    pub fn detach(&self) {
        let _ = self.ask(Cmd::Detach);
    }
    pub fn close(&self) {
        self.show.lock().unwrap().forget();
        self.send(Cmd::Close);
    }

    /// Plays a place of its own, a clip's preview for one.
    pub fn open(&self, place: &[u8]) -> Result<(), String> {
        let mut show = self.show.lock().unwrap();
        show.forget();
        self.ask(|r| Cmd::Open(place.to_vec(), r))
    }

    /// Brings the film in the engine up to `project`, opening it when it
    /// isn't there. Only what changed is sent, so this can follow every edit.
    /// With `wait`, returns once everybody is there and all is loaded.
    pub fn show(&self, project: &Project, lib: &Library, dir: &Path, wait: bool) -> Result<(), String> {
        let mut show = self.show.lock().unwrap();
        let (own, compiled) = live::compiled(project, lib);
        let project = own.as_ref().unwrap_or(project);
        // (a sound that can't be had is no reason not to show the film)
        crate::supply(&compiled, dir);
        crate::supply_pictures(project, dir);
        if let Some(place) = show.place(project, dir)? {
            if let Err(e) = self.ask(|r| Cmd::Open(place, r)) {
                show.forget();
                return Err(e);
            }
        }
        if let Some(u) = show.update(project, lib, &compiled) {
            if let Err(e) = self.ask(|r| Cmd::Change(u, wait, r)) {
                show.forget();
                return Err(e);
            }
        }
        self.view.lock().unwrap().load(project, &compiled, &show, dir);
        Ok(())
    }
    /// What there is to see right now, as a PNG.
    pub fn picture(&self) -> Result<Vec<u8>, String> {
        self.ask(Cmd::Picture)
    }
    pub fn play(&self, on: bool) {
        self.send(Cmd::Set("ReelPlaying", on.to_string()));
    }
    pub fn seek(&self, t: f32) {
        self.send(Cmd::Set("ReelSeek", format!("{t}")));
    }
    pub fn rate(&self, r: f32) {
        self.send(Cmd::Set("ReelRate", format!("{r}")));
    }
    pub fn orbit(&self, degrees: f32) {
        self.send(Cmd::Set("ReelOrbit", format!("{degrees}")));
    }
    pub fn zoom(&self, k: f32) {
        self.send(Cmd::Set("ReelZoom", format!("{k}")));
    }
    /// Signs in with a session that was made for this app; how that went
    /// is in the state a moment later.
    pub fn use_session(&self, cookie: String) -> Result<(), String> {
        self.ask(|r| Cmd::Session(cookie, r))
    }
    pub fn sign_out(&self) {
        self.send(Cmd::SignOut);
    }

    /// Export: the film played with a fixed step, frame after frame.
    pub fn export_start(&self, place: Vec<u8>, size: [u32; 2], fps: u32) -> Result<(), String> {
        let mut show = self.show.lock().unwrap();
        show.forget();
        self.ask(|r| Cmd::ExportStart(place, size, fps, r))
    }
    /// RGBA of frame `n`; ask in order.
    pub fn export_frame(&self, n: u32) -> Result<Vec<u8>, String> {
        self.ask(|r| Cmd::ExportFrame(n, r))
    }
    pub fn export_end(&self) {
        self.send(Cmd::ExportEnd);
    }
}

impl reel_director::tools::Engine for Engine {
    fn show(&self, project: &Project, lib: &Library, dir: &Path) -> Result<(), String> {
        Engine::show(self, project, lib, dir, true)
    }
    fn luau(&self, code: &str) -> Result<Value, String> {
        self.ask(|r| Cmd::Luau(code.to_string(), r))
    }
    fn capture(&self, time: f32, size: [u32; 2], probe: &str) -> Result<(Vec<u8>, Value), String> {
        self.ask(|r| Cmd::Capture(time, size, probe.into(), r))
    }
    fn sheet(&self, times: &[f32], size: [u32; 2], probe: &str) -> Result<(Vec<u8>, Vec<Value>), String> {
        if let [t] = times {
            return self.ask(|r| Cmd::Capture(*t, size, probe.into(), r)).map(|(p, v)| (p, vec![v]));
        }
        let (mut frames, mut seen) = (Vec::new(), Vec::new());
        for t in times {
            let (png, v) = self.ask(|r| Cmd::Capture(*t, size, probe.into(), r))?;
            frames.push(image::load_from_memory(&png).map_err(|e| e.to_string())?.to_rgb8());
            seen.push(v);
        }
        Ok((sheet(&frames)?, seen))
    }
}

/// Frames side by side in reading order, as a PNG.
fn sheet(frames: &[image::RgbImage]) -> Result<Vec<u8>, String> {
    const GAP: u32 = 6;
    let (w, h) = frames.first().map(|f| f.dimensions()).ok_or("no frames")?;
    let n = frames.len() as u32;
    // As close to a square as it gets: models look at squares.
    let cols = (1..=n).min_by_key(|c| (c * (w + GAP)).max(n.div_ceil(*c) * (h + GAP))).unwrap();
    let mut out = image::RgbImage::from_pixel(cols * (w + GAP) - GAP, n.div_ceil(cols) * (h + GAP) - GAP, image::Rgb([255, 255, 255]));
    for (i, f) in frames.iter().enumerate() {
        let i = i as u32;
        image::imageops::replace(&mut out, f, ((i % cols) * (w + GAP)) as i64, ((i / cols) * (h + GAP)) as i64);
    }
    let mut png = std::io::Cursor::new(Vec::new());
    out.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

/// Rustudio plays with Studio's own content (default faces, sounds, sky,
/// fonts), which it downloads from Roblox once.
pub fn install_content(progress: &dyn Fn(&str)) -> Result<(), String> {
    if rustudio_core::default_scripts::studio_dir().is_some() {
        return Ok(());
    }
    rustudio_core::studio_content::install(progress).map(|_| ())
}

struct Export {
    fps: u32,
    next: u32,
    back: [u32; 2],
}

fn run(opts: Options, rx: Receiver<Cmd>, state: Arc<Mutex<State>>, view: Arc<Mutex<View>>) {
    let put = |f: &dyn Fn(&mut State)| f(&mut state.lock().unwrap());
    let fail = |e: String| put(&|s| {
        s.phase = "failed".into();
        s.error = e.clone();
    });
    if let Err(e) = install_content(&|line| put(&|s| {
        s.phase = "installing".into();
        s.note = line.into();
    })) {
        return fail(format!("Roblox's default content couldn't be downloaded: {e}"));
    }
    let mut stage = match Stage::new(opts.size) {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    if opts.account {
        stage.game.account.restore();
    }
    let gpu = stage.gpu();
    put(&|s| {
        s.phase = "idle".into();
        s.note.clear();
        s.gpu = gpu.clone();
    });
    // Someone waiting for the film to be ready.
    let mut opening: Option<(Reply<()>, Instant)> = None;
    // Someone waiting for a change to be on show.
    let mut changing: Option<(Reply<()>, u64, Instant)> = None;
    // Someone waiting for a picture, and the frames until it is taken.
    let mut picture: Option<(Reply<Vec<u8>>, i32)> = None;
    let mut export: Option<Export> = None;
    let (mut camera, mut nudge, mut looped, mut stepped) = (None::<String>, None::<Nudge>, false, Instant::now());
    let (mut frames, mut since, mut fps) = (0u32, Instant::now(), 0.0);
    loop {
        // While nothing is on show there is nothing to draw: wait for work.
        let live = stage.game.is_playing() && export.is_none() && (stage.windowed() || opening.is_some() || changing.is_some() || picture.is_some());
        let cmd = if live {
            match rx.try_recv() {
                Ok(c) => Some(c),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        } else {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(c) => Some(c),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            }
        };
        match cmd {
            Some(Cmd::Attach(to, size, r)) => {
                if export.is_none() {
                    stage.resize(size);
                }
                let _ = r.send(stage.attach(Some((to, size))));
            }
            Some(Cmd::Detach(r)) => {
                let _ = r.send(stage.attach(None));
            }
            Some(Cmd::Open(place, r)) => {
                if let Some((old, _)) = opening.take() {
                    let _ = old.send(Err("another film was opened".into()));
                }
                if export.is_some() {
                    let _ = r.send(Err("an export is running".into()));
                    continue;
                }
                put(&|s| {
                    s.phase = "loading".into();
                    s.error.clear();
                    s.missing.clear();
                    s.time = 0.0;
                });
                (camera, nudge, looped) = (None, None, false);
                if let Some((old, ..)) = changing.take() {
                    let _ = old.send(Err("another film was opened".into()));
                }
                match stage.open(&place, &opts.scratch, None) {
                    Ok(()) => opening = Some((r, Instant::now() + Duration::from_secs(120))),
                    Err(e) => {
                        put(&|s| {
                            s.phase = "idle".into();
                            s.error = e.clone();
                        });
                        let _ = r.send(Err(e));
                    }
                }
            }
            Some(Cmd::Close) => {
                stage.close();
                put(&|s| s.phase = "idle".into());
            }
            Some(Cmd::Set(name, v)) => {
                if stage.game.is_playing() {
                    stage.set(name, &v);
                }
            }
            Some(Cmd::Luau(code, r)) => {
                let _ = r.send(stage.luau(&code));
            }
            Some(Cmd::Change(u, wait, r)) => {
                if !stage.game.is_playing() {
                    let _ = r.send(Err("the film was closed".into()));
                    continue;
                }
                // (what a finger holds goes back first, and is taken up again)
                if nudge.is_some() && view.lock().unwrap().holding() {
                    stage.game.run_luau(Side::Client, "shared.ReelNudge()");
                }
                let sent = if u.build.is_empty() { Ok(()) } else { stage.send(Side::Server, "ReelBuild", &u.build) }.and_then(|_| stage.send(Side::Client, "ReelApply", &u.apply));
                nudge = None;
                match sent {
                    Ok(()) if wait => changing = Some((r, u.n, Instant::now() + Duration::from_secs(60))),
                    other => {
                        let _ = r.send(other);
                    }
                }
            }
            Some(Cmd::Picture(r)) => picture = Some((r, 40)),
            Some(Cmd::Capture(t, size, probe, r)) => {
                let _ = r.send(if stage.game.is_playing() {
                    // The film's own picture, whatever the window shows.
                    let (was, playing, back) = (stage.number("ReelTime"), stage.attribute("ReelPlaying") == Some(Value::Bool(true)), stage.size());
                    stage.private = true;
                    stage.set("ReelCam", "nil");
                    stage.resize(size);
                    stage.show(t, Duration::from_secs(20));
                    let shot = stage.png().and_then(|p| Ok((p, stage.luau(&probe)?)));
                    stage.set("ReelSeek", &format!("{was}"));
                    stage.set("ReelPlaying", &playing.to_string());
                    stage.resize(back);
                    if let Some(c) = &camera {
                        stage.set("ReelCam", c);
                    }
                    stage.frame();
                    stage.private = false;
                    shot
                } else {
                    Err("no film is open".into())
                });
            }
            Some(Cmd::ExportStart(place, size, rate, r)) => {
                let back = stage.size();
                stage.resize(size);
                put(&|s| s.phase = "exporting".into());
                let started = stage.open(&place, &opts.scratch, Some(1.0 / rate as f32)).and_then(|_| {
                    stage.set("ReelPlaying", "false");
                    stage.wait_ready(Duration::from_secs(180), |_| true)
                });
                match started {
                    Ok(()) => {
                        warm(&mut stage);
                        export = Some(Export { fps: rate, next: 0, back });
                        let _ = r.send(Ok(()));
                    }
                    Err(e) => {
                        stage.close();
                        stage.resize(back);
                        put(&|s| s.phase = "idle".into());
                        let _ = r.send(Err(e));
                    }
                }
            }
            Some(Cmd::ExportFrame(n, r)) => {
                let _ = r.send(match &mut export {
                    None => Err("no export is running".into()),
                    Some(x) if x.next != n => Err(format!("frame {} comes next", x.next)),
                    Some(x) => {
                        x.next += 1;
                        // A jump each frame, so a frame is always its own time.
                        stage.set("ReelSeek", &format!("{}", n as f64 / x.fps as f64));
                        stage.frame();
                        stage.pixels()
                    }
                });
            }
            Some(Cmd::ExportEnd) => {
                if let Some(x) = export.take() {
                    stage.close();
                    stage.game.fixed_dt = None;
                    stage.resize(x.back);
                    put(&|s| s.phase = "idle".into());
                }
            }
            Some(Cmd::Session(cookie, r)) => {
                let a = &mut stage.game.account;
                a.add_error = None;
                a.cookie_input = cookie;
                a.add_account();
                let _ = r.send(Ok(()));
            }
            Some(Cmd::SignOut) => stage.game.account.sign_out(),
            None => {}
        }
        if live {
            let dt = stepped.elapsed().as_secs_f32().min(0.1);
            stepped = Instant::now();
            let [w, h] = stage.size();
            // (never waits for whoever is reading the view: the next frame will do)
            if let Some(eye) = view.try_lock().ok().map(|mut v| v.step(dt, stage.number("ReelTime"), w as f32 / h as f32)) {
                let c = eye.camera.map(|c| format!("\"{}\"", c.map(|v| format!("{v:.4}")).join(" ")));
                if c != camera {
                    stage.set("ReelCam", c.as_deref().unwrap_or("nil"));
                    camera = c;
                }
                if eye.on != looped {
                    stage.set("ReelLoop", &eye.on.to_string());
                    looped = eye.on;
                }
                if let Some(t) = eye.seek {
                    stage.set("ReelSeek", &format!("{t}"));
                }
                if eye.nudge != nudge {
                    let call = match &eye.nudge {
                        Some(n) => format!("{:?}, {:?}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}", n.model, n.part, n.by[0], n.by[1], n.by[2], n.yaw, n.pivot[0], n.pivot[1], n.pivot[2], n.grow[0], n.grow[1], n.grow[2], n.times),
                        None => String::new(),
                    };
                    stage.game.run_luau(Side::Client, &format!("if shared.ReelNudge then shared.ReelNudge({call}) end"));
                    nudge = eye.nudge;
                }
                stage.lines = eye.lines;
            }
            stage.frame();
            frames += 1;
            if since.elapsed() > Duration::from_secs(1) {
                fps = frames as f32 / since.elapsed().as_secs_f32();
                (frames, since) = (0, Instant::now());
            }
        }
        if let Some((r, until)) = opening.take() {
            if stage.ready() {
                put(&|s| s.phase = "ready".into());
                let _ = r.send(Ok(()));
            } else if !stage.game.is_playing() || Instant::now() > until {
                let e = stage.errors().pop().unwrap_or_else(|| "the film didn't finish loading".into());
                put(&|s| {
                    s.phase = "idle".into();
                    s.error = e.clone();
                });
                let _ = r.send(Err(e));
            } else {
                opening = Some((r, until));
            }
        }
        if let Some((r, n)) = picture.take() {
            let busy = stage.game.assets.busy() || stage.game.materials_busy();
            if !stage.game.is_playing() {
                let _ = r.send(Err("no film is open".into()));
            } else if n <= 0 && (!busy || n < -600) {
                let _ = r.send(stage.png());
            } else {
                picture = Some((r, n - 1));
            }
        }
        if let Some((r, n, until)) = changing.take() {
            // (what is still missing by then is reported as missing)
            if stage.number("ReelVersion") as u64 >= n || Instant::now() > until {
                let _ = r.send(Ok(()));
            } else if !stage.game.is_playing() {
                let _ = r.send(Err("the film was closed".into()));
            } else {
                changing = Some((r, n, until));
            }
        }
        for (level, line) in stage.game.account.poll() {
            let _ = (level, line);
        }
        let account = {
            let a = &stage.game.account;
            Account {
                signed_in: a.signed_in(),
                name: match &a.state {
                    SessionState::SignedIn(n) => n.clone(),
                    _ => String::new(),
                },
                note: a.add_error.clone().unwrap_or_default(),
            }
        };
        let playing = stage.game.is_playing();
        let now = playing.then(|| (stage.number("ReelTime"), stage.number("ReelLength"), stage.attribute("ReelPlaying") == Some(Value::Bool(true)), stage.text("ReelScene"), stage.text("ReelMissing"), stage.text("ReelError")));
        put(&|s| {
            s.fps = fps;
            s.account = account.clone();
            if let Some((time, length, playing, scene, missing, error)) = &now {
                (s.time, s.length, s.playing) = (*time, *length, *playing);
                s.scene = scene.clone();
                s.missing = missing.clone();
                if !error.is_empty() {
                    s.error = error.clone();
                }
            }
        });
    }
}

/// Looks at every shot once, so nothing pops in while filming.
pub fn warm(stage: &mut Stage) {
    let length = stage.number("ReelLength");
    let mut t = 0.0;
    while t < length {
        stage.show(t, Duration::from_secs(20));
        t += 2.0;
    }
    stage.show(0.0, Duration::from_secs(5));
}
