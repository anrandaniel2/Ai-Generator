//! Films in Rustudio's engine. `Stage` owns one Rustudio `Game` and draws it
//! into a texture; `Engine` runs a stage on its own thread for the app, the
//! director's preview tool and the exporter; `mix` makes the soundtrack.

pub mod engine;
pub mod mix;
mod stage;

pub use engine::{Engine, State};
pub use stage::{Stage, Target};

/// Puts the synthesised sounds where the engine looks for content.
pub fn register_sounds() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for (key, ..) in reel_director::sfx::SOUNDS {
            if let Some(wav) = reel_director::sfx::wav(key) {
                rustudio_core::assets::register_generated(&reel_director::sfx::uri(key), wav);
            }
        }
    });
}

/// Puts the recordings and the catalogue's sounds a film uses where the
/// engine looks for content, downloading what isn't here yet. Returns what
/// couldn't be had.
pub fn supply(film: &reel_director::compile::Compiled, dir: &std::path::Path) -> Vec<String> {
    use std::collections::BTreeSet;
    use std::sync::{LazyLock, Mutex};
    static HERE: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(Mutex::default);
    let lock = || HERE.lock().unwrap_or_else(|e| e.into_inner());
    let want: Vec<String> = {
        let here = lock();
        film.scenes.iter().flat_map(|s| &s.sfx).map(|c| c.id.clone()).collect::<BTreeSet<_>>().into_iter().filter(|u| !here.contains(u)).collect()
    };
    let web = &reel_director::net::Web::default();
    let mut lost = Vec::new();
    for some in want.chunks(4) {
        let got: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = some.iter().map(|u| s.spawn(move || reel_director::tunes::supply(web, dir, u))).collect();
            jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
        });
        for (uri, r) in some.iter().zip(got) {
            match r {
                Some(Ok(bytes)) => {
                    rustudio_core::assets::register_generated(uri, bytes);
                    lock().insert(uri.clone());
                }
                Some(Err(e)) => lost.push(e),
                None => {}
            }
        }
    }
    lost
}

/// Asset files through Rustudio's loader: its disk cache, then Roblox with
/// the signed-in session when there is one. Refusals stay refusals.
pub struct EngineAssets;

impl reel_director::net::Assets for EngineAssets {
    fn fetch(&self, id: u64) -> Result<std::sync::Arc<Vec<u8>>, String> {
        rustudio_core::assets::content_blocking(&format!("rbxassetid://{id}"))
    }
}
