//! A stage on its own thread, driven by messages: the app's preview window,
//! the director's previews and the exporter share it.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui_wgpu::wgpu::SurfaceTarget;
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
    Capture(f32, Reply<Vec<u8>>),
    ExportStart(Vec<u8>, [u32; 2], u32, Reply<()>),
    ExportFrame(u32, Reply<Vec<u8>>),
    ExportEnd,
    SignIn,
    CancelSignIn,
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
    pub code: String,
    pub note: String,
}

#[derive(Clone)]
pub struct Engine {
    tx: Arc<Mutex<Sender<Cmd>>>,
    state: Arc<Mutex<State>>,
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
        std::thread::Builder::new()
            .name("reel-engine".into())
            // Luau and the decoders were written for a main thread's stack.
            .stack_size(32 << 20)
            .spawn(move || run(opts, rx, shared))
            .expect("engine thread");
        Engine { tx: Arc::new(Mutex::new(tx)), state }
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
        self.send(Cmd::Close);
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
    pub fn sign_in(&self) {
        self.send(Cmd::SignIn);
    }
    pub fn cancel_sign_in(&self) {
        self.send(Cmd::CancelSignIn);
    }
    pub fn sign_out(&self) {
        self.send(Cmd::SignOut);
    }

    /// Export: the film played with a fixed step, frame after frame.
    pub fn export_start(&self, place: Vec<u8>, size: [u32; 2], fps: u32) -> Result<(), String> {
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
    fn open(&self, place: &[u8]) -> Result<(), String> {
        self.ask(|r| Cmd::Open(place.to_vec(), r))
    }
    fn luau(&self, code: &str) -> Result<Value, String> {
        self.ask(|r| Cmd::Luau(code.to_string(), r))
    }
    fn capture(&self, time: f32) -> Result<Vec<u8>, String> {
        self.ask(|r| Cmd::Capture(time, r))
    }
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

fn run(opts: Options, rx: Receiver<Cmd>, state: Arc<Mutex<State>>) {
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
    let mut export: Option<Export> = None;
    let (mut frames, mut since, mut fps) = (0u32, Instant::now(), 0.0);
    loop {
        // While nothing is on show there is nothing to draw: wait for work.
        let live = stage.game.is_playing() && export.is_none() && (stage.windowed() || opening.is_some());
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
            Some(Cmd::Capture(t, r)) => {
                let _ = r.send(if stage.game.is_playing() {
                    let (was, playing) = (stage.number("ReelTime"), stage.attribute("ReelPlaying") == Some(Value::Bool(true)));
                    stage.show(t, Duration::from_secs(20));
                    let shot = stage.png();
                    stage.set("ReelSeek", &format!("{was}"));
                    stage.set("ReelPlaying", &playing.to_string());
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
            Some(Cmd::SignIn) => stage.game.account.browser_sign_in(),
            Some(Cmd::CancelSignIn) => {
                if let Some(q) = &stage.game.account.quick {
                    q.cancel();
                }
            }
            Some(Cmd::SignOut) => stage.game.account.sign_out(),
            None => {}
        }
        if live {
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
                code: a.quick.as_ref().and_then(|q| q.code.lock().unwrap().clone()).unwrap_or_default(),
                note: a.add_error.clone().or_else(|| a.quick.as_ref().map(|q| q.note.lock().unwrap().clone())).unwrap_or_default(),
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
