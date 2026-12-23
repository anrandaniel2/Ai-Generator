//! The film on the command line.
//!
//!   reel check   PROJECT.json
//!   reel build   PROJECT.json OUT.rbxl
//!   reel shots   PROJECT.json OUT_DIR T,T,...
//!   reel render  PROJECT.json OUT.mp4 [--fps N] [--size WxH]     (needs ffmpeg)
//!   reel live    PROJECT.json OUT_DIR         (the film put together step by step, as the live view shows it)
//!   reel preview ID|FILE OUT_DIR [R15|R6]
//!   reel vfx     OUT_DIR [KEY,...]          (the effects of the catalogue, each at six moments)
//!   reel direct  STORY.txt PROJECT.json       (needs NVIDIA_API_KEY)
//!   reel mcp     PROJECT.json                 (JSON-RPC lines on stdin/stdout)

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use reel_director::{agent, library::Library, mcp, model::{Frame, Project, Rig}, net::Web, place, tools::Studio, validate, vfx, view};
use reel_stage::{engine, mix, Engine, EngineAssets, Stage};

fn die(e: impl std::fmt::Display) -> ! {
    eprintln!("reel: {e}");
    exit(1)
}

fn library() -> Library {
    let mut l = Library::from_json(include_bytes!("../../../library/library.json")).unwrap_or_else(|e| die(e));
    if let Ok(extra) = std::fs::read("library.local.json") {
        for e in Library::from_json(&extra).unwrap_or_else(|e| die(e)).entries {
            l.merge(e);
        }
    }
    l
}

fn load(path: &str) -> (Project, PathBuf) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| die(format!("{path}: {e}")));
    let p = serde_json::from_slice(&bytes).unwrap_or_else(|e| die(format!("{path}: {e}")));
    (p, Path::new(path).parent().unwrap_or(Path::new(".")).to_path_buf())
}

fn build(p: &Project, dir: &Path) -> place::Built {
    let b = place::build(p, &library(), dir).unwrap_or_else(|e| die(e));
    for n in &b.compiled.notes {
        eprintln!("note: {n}");
    }
    if !b.compiled.problems.is_empty() {
        die(b.compiled.problems.join("\n"));
    }
    reel_stage::supply_pictures(p, dir);
    b
}

fn stage(size: [u32; 2], place: &[u8], fps: u32) -> Stage {
    std::env::set_var("RUSTUDIO_NO_AUDIO", "1");
    engine::install_content(&|l| eprintln!("{l}")).unwrap_or_else(|e| die(e));
    let mut s = Stage::new(size).unwrap_or_else(|e| die(e));
    eprintln!("GPU: {}", s.gpu());
    let t = Instant::now();
    s.open(place, &std::env::temp_dir().join("reel"), Some(1.0 / fps as f32)).unwrap_or_else(|e| die(e));
    s.set("ReelPlaying", "false");
    let r = s.wait_ready(Duration::from_secs(300), |_| true);
    for e in s.errors() {
        eprintln!("engine: {e}");
    }
    r.unwrap_or_else(|e| die(e));
    eprintln!("ready after {:.1}s, {:.1}s long; animations missing: [{}]", t.elapsed().as_secs_f32(), s.number("ReelLength"), s.text("ReelMissing"));
    s
}

fn report(s: &mut Stage) {
    for e in s.errors() {
        eprintln!("engine: {e}");
    }
    if !s.text("ReelError").is_empty() {
        eprintln!("film: {}", s.text("ReelError"));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1).cloned());
    let size = flag("--size").and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?])));
    let fps: Option<u32> = flag("--fps").and_then(|v| v.parse().ok());
    // A film is drawn the way it was made unless told otherwise.
    let picture = |p: &Project| (size.unwrap_or_else(|| p.frame.size()), fps.unwrap_or(p.frame.fps));
    let (size, fps) = (size.unwrap_or([1280u32, 720]), fps.unwrap_or(30));
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or_else(|| die("missing argument; see the top of main.rs"));
    match arg(0) {
        "check" => {
            let (p, _) = load(arg(1));
            let r = validate::check(&p, &library());
            println!("{}", serde_json::to_string_pretty(&r).unwrap());
            exit(!r.problems.is_empty() as i32)
        }
        "build" => {
            let (p, dir) = load(arg(1));
            std::fs::write(arg(2), build(&p, &dir).bytes).unwrap_or_else(|e| die(e));
        }
        "shots" => {
            let (p, dir) = load(arg(1));
            let (size, fps) = picture(&p);
            let b = build(&p, &dir);
            let mut s = stage(size, &b.bytes, fps);
            std::fs::create_dir_all(arg(2)).unwrap_or_else(|e| die(e));
            for t in arg(3).split(',').filter_map(|t| t.trim().parse::<f32>().ok()) {
                s.show(t, Duration::from_secs(60));
                // particles and exposure need a moment
                for _ in 0..12 {
                    s.frame();
                }
                let f = format!("{}/{t:07.2}.png", arg(2));
                std::fs::write(&f, s.png().unwrap_or_else(|e| die(e))).unwrap_or_else(|e| die(e));
                eprintln!("{f} {}", s.text("ReelScene"));
            }
            report(&mut s);
        }
        "render" => {
            let (p, dir) = load(arg(1));
            let (size, fps) = picture(&p);
            let b = build(&p, &dir);
            reel_stage::supply(&b.compiled, &dir);
            let (sound, lost) = mix::mix(&b.compiled, |u| mix::fetch(&dir, u));
            for l in lost {
                eprintln!("no sound: {l}");
            }
            let wav = std::env::temp_dir().join("reel-mix.wav");
            std::fs::write(&wav, mix::wav(&sound)).unwrap_or_else(|e| die(e));
            let mut s = stage(size, &b.bytes, fps);
            engine::warm(&mut s);
            report(&mut s);
            let mut ff = Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", size[0], size[1]), "-r", &fps.to_string(), "-i", "-", "-i"])
                .arg(&wav)
                .args(["-c:v", "libx264", "-preset", "medium", "-crf", "21", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart", "-shortest", arg(2)])
                .stdin(Stdio::piped())
                .spawn()
                .unwrap_or_else(|e| die(format!("ffmpeg: {e}")));
            let mut pipe = ff.stdin.take().unwrap();
            let n = (s.number("ReelLength") * fps as f32) as u32;
            let t0 = Instant::now();
            for i in 0..n {
                s.set("ReelSeek", &format!("{}", i as f64 / fps as f64));
                s.frame();
                pipe.write_all(&s.pixels().unwrap_or_else(|e| die(e))).unwrap_or_else(|e| die(e));
                if i % 60 == 0 {
                    eprintln!("frame {i}/{n}, {:.0}s", t0.elapsed().as_secs_f32());
                }
            }
            drop(pipe);
            report(&mut s);
            if !ff.wait().is_ok_and(|s| s.success()) {
                die("ffmpeg failed");
            }
        }
        "live" => {
            let (whole, dir) = load(arg(1));
            let lib = library();
            std::fs::create_dir_all(arg(2)).unwrap_or_else(|e| die(e));
            std::env::set_var("RUSTUDIO_NO_AUDIO", "1");
            let e = Engine::start(engine::Options { scratch: std::env::temp_dir().join("reel"), account: false, size });
            let shot = |name: &str| {
                let t = Instant::now();
                let png = e.picture().unwrap_or_else(|e| die(e));
                std::fs::write(format!("{}/{name}.png", arg(2)), png).unwrap_or_else(|e| die(e));
                eprintln!("{name}.png {:.1}s {:?}", t.elapsed().as_secs_f32(), e.state());
            };
            let show = |p: &Project| {
                let t = Instant::now();
                e.show(p, &lib, &dir, true).unwrap_or_else(|e| die(e));
                eprintln!("shown in {:.2}s", t.elapsed().as_secs_f32());
            };
            let aspect = size[0] as f32 / size[1] as f32;
            e.view.lock().unwrap().on = true;
            // everybody, before there is a scene
            let mut p = Project { scenes: vec![], ..whole.clone() };
            show(&p);
            shot("1-cast");
            // the first scene, then something built in it, then moved by hand
            let first = whole.scenes.first().cloned().unwrap_or_else(|| die("no scenes"));
            p.scenes.push(first.clone());
            show(&p);
            e.view.lock().unwrap().enter(&first.id);
            shot("2-scene");
            let throne = serde_json::json!({ "id": "throne", "name": "Throne", "at": [0, 0, 0], "parts": [
                { "name": "Seat", "at": [0, 1.2, 0], "size": [3, 0.5, 3], "color": [150, 30, 50], "material": "Fabric" },
                { "name": "Back", "at": [0, 3.4, 1.3], "size": [3, 4.2, 0.4], "color": [212, 175, 55], "material": "Metal" },
                { "name": "Base", "at": [0, 0.5, 0], "size": [2.6, 1, 2.6], "color": [120, 90, 40], "material": "Wood" },
                { "name": "Jewel", "shape": "ball", "at": [0, 5.8, 1.3], "size": [0.8, 0.8, 0.8], "color": [90, 230, 255], "material": "Neon", "light": 10 }
            ] });
            p.scenes[0].objects.push(serde_json::from_value(throne).unwrap());
            show(&p);
            {
                let mut v = e.view.lock().unwrap();
                v.attend(&first.id, "object:throne");
                v.select("object:throne");
            }
            std::thread::sleep(Duration::from_secs(1));
            shot("3-built");
            let next = view::change(&mut p, &lib, &first.id, "object:throne", 0.0, &view::Edit { by: Some([4.0, 0.0, 2.0]), turn: Some(60.0), color: Some([40, 90, 200]), ..Default::default() }).unwrap_or_else(|e| die(e));
            show(&p);
            e.view.lock().unwrap().focus(&next);
            std::thread::sleep(Duration::from_secs(1));
            shot("4-moved");
            // a finger holds it: the change isn't in the project yet
            {
                let mut v = e.view.lock().unwrap();
                v.touch("down", [0.5, 0.5], aspect);
                v.touch("move", [0.68, 0.58], aspect);
            }
            std::thread::sleep(Duration::from_secs(1));
            shot("5-held");
            e.view.lock().unwrap().touch("cancel", [0.0; 2], aspect);
            // the whole film, and one of its own pictures out of the live view
            show(&whole);
            let last = whole.scenes.last().unwrap();
            e.view.lock().unwrap().enter(&last.id);
            std::thread::sleep(Duration::from_secs(1));
            shot("6-last");
            for (name, frame) in [("7-film", "16:9"), ("8-tall", "9:16")] {
                let size = Frame { aspect: frame.into(), ..Default::default() }.at(540);
                let (png, seen) = reel_director::tools::Engine::capture(&e, 6.0, size, "return workspace:GetAttribute('ReelScene')").unwrap_or_else(|e| die(e));
                std::fs::write(format!("{}/{name}.png", arg(2)), png).unwrap_or_else(|e| die(e));
                eprintln!("{name}.png {seen}");
            }
            if !e.state().error.is_empty() || !e.state().missing.is_empty() {
                die(format!("{:?}", e.state()));
            }
        }
        "preview" => {
            let lib = library();
            let rig = if args.get(3).is_some_and(|r| r == "R6") { Rig::R6 } else { Rig::R15 };
            let e = lib.get(arg(1).parse().unwrap_or(0)).cloned().unwrap_or_else(|| die("not in the library"));
            let place = place::preview(&e, rig, 1.0, true, None, Default::default(), Path::new(".")).unwrap_or_else(|e| die(e));
            let mut s = stage([480, 480], &place, fps);
            std::fs::create_dir_all(arg(2)).unwrap_or_else(|e| die(e));
            for i in 0..4 {
                s.show(e.info.duration.max(1.0) * i as f32 / 4.0, Duration::from_secs(60));
                std::fs::write(format!("{}/{}-{rig:?}-{i}.png", arg(2), e.id), s.png().unwrap_or_else(|e| die(e))).unwrap_or_else(|e| die(e));
            }
            report(&mut s);
        }
        "vfx" => {
            std::fs::create_dir_all(arg(1)).unwrap_or_else(|e| die(e));
            std::env::set_var("RUSTUDIO_NO_AUDIO", "1");
            let mut st = Studio::new(Project::default(), library(), PathBuf::from(arg(1)), Arc::new(Web::default()), Arc::new(EngineAssets));
            st.engine = Some(Arc::new(Engine::start(engine::Options { scratch: std::env::temp_dir().join("reel"), account: false, size: [960, 540] })));
            let only: Vec<&str> = args.get(2).map(|a| a.split(',').collect()).unwrap_or_default();
            for e in vfx::search("", "", 999).into_iter().filter(|e| only.is_empty() || only.contains(&e.key.as_str())) {
                let t = Instant::now();
                match st.call("preview_vfx", &serde_json::json!({ "vfx": e.key })) {
                    Ok(o) => {
                        std::fs::write(format!("{}/fx-{}.png", arg(1), e.key), o.png.unwrap_or_default()).unwrap_or_else(|e| die(e));
                        eprintln!("{} {:.1}s", e.key, t.elapsed().as_secs_f32());
                    }
                    Err(why) => eprintln!("{} FAILED: {why}", e.key),
                }
            }
        }
        "direct" => {
            let story = std::fs::read_to_string(arg(1)).unwrap_or_else(|e| die(e));
            let one = agent::Config {
                key: std::env::var("NVIDIA_API_KEY").unwrap_or_default(),
                model: std::env::var("NIM_MODEL").unwrap_or_else(|_| agent::DEFAULT_MODEL.into()),
                ..Default::default()
            };
            let cfg = agent::Config { helpers: Some(agent::Helpers { config: Box::new(one.clone()), act: true, at_once: 3 }), ..one };
            let dir = Path::new(arg(2)).parent().unwrap_or(Path::new(".")).to_path_buf();
            let mut st = Studio::new(Project::default(), library(), dir, Arc::new(Web::default()), Arc::new(EngineAssets));
            std::env::set_var("RUSTUDIO_NO_AUDIO", "1");
            st.engine = Some(Arc::new(Engine::start(engine::Options { scratch: std::env::temp_dir().join("reel"), account: false, size: [960, 540] })));
            st.voices = (!cfg.key.is_empty()).then(|| Arc::new(reel_director::voice::Voices::new(st.http.clone(), &cfg.key)));
            let r = agent::direct(&cfg, &mut st, None, &story, &|agent, e| {
                eprintln!("{agent} {}", serde_json::to_string(&e).unwrap());
                true
            });
            std::fs::write(arg(2), serde_json::to_string_pretty(&st.project).unwrap()).unwrap_or_else(|e| die(e));
            r.unwrap_or_else(|e| die(e));
        }
        "mcp" => {
            let path = arg(1).to_string();
            let (p, dir) = if Path::new(&path).exists() { load(&path) } else { (Project::default(), Path::new(&path).parent().map(PathBuf::from).unwrap_or_default()) };
            let mut st = Studio::new(p, library(), dir, Arc::new(Web::default()), Arc::new(EngineAssets));
            std::env::set_var("RUSTUDIO_NO_AUDIO", "1");
            st.engine = Some(Arc::new(Engine::start(engine::Options { scratch: std::env::temp_dir().join("reel"), account: false, size: [960, 540] })));
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let Ok(msg) = serde_json::from_str(&line) else { continue };
                let before = st.project.clone();
                if let Some(r) = mcp::handle(&mut st, &msg) {
                    println!("{r}");
                }
                if st.project != before {
                    std::fs::write(&path, serde_json::to_string_pretty(&st.project).unwrap()).unwrap_or_else(|e| die(e));
                }
            }
        }
        other => die(format!("no command '{other}'")),
    }
}
