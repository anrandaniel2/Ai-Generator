//! Films in Rustudio's engine. `Stage` owns one Rustudio `Game` and draws it
//! into a texture; `Engine` runs a stage on its own thread for the app, the
//! director's preview tool and the exporter; `mix` makes the soundtrack.

pub mod engine;
pub mod mix;
mod stage;

pub use engine::{Engine, State};
pub use stage::{Stage, Target};

/// Our sounds are files in the engine's content folder, `rbxasset://reel/…`:
/// content made while running (`rbxtemp://`) isn't looked for when it plays a
/// sound. None before the content is installed, as a folder there would be
/// taken for it.
fn place(uri: &str) -> Option<std::path::PathBuf> {
    let content = rustudio_core::assets::content_dir();
    content.is_dir().then(|| content.join(uri.strip_prefix("rbxasset://").unwrap_or(uri)))
}

fn put(uri: &str, bytes: &[u8]) {
    let Some(file) = place(uri) else { return };
    let part = file.with_extension("part");
    let done = std::fs::create_dir_all(file.parent().unwrap()).and_then(|_| std::fs::write(&part, bytes)).and_then(|_| std::fs::rename(&part, &file));
    if let Err(e) = done {
        eprintln!("{}: {e}", file.display());
    }
}

/// Puts the synthesised sounds where the engine looks for content.
pub fn register_sounds() {
    for (key, ..) in reel_director::sfx::SOUNDS {
        let uri = reel_director::sfx::uri(key);
        if place(&uri).is_some_and(|f| !f.exists()) {
            if let Some(wav) = reel_director::sfx::wav(key) {
                put(&uri, &wav);
            }
        }
    }
}

/// Puts the recordings and the catalogue's sounds a film uses where the
/// engine looks for content, downloading what isn't here yet. Returns what
/// couldn't be had.
pub fn supply(film: &reel_director::compile::Compiled, dir: &std::path::Path) -> Vec<String> {
    use std::collections::BTreeSet;
    register_sounds();
    let want: Vec<String> = film.scenes.iter().flat_map(|s| &s.sfx).map(|c| c.id.clone()).collect::<BTreeSet<_>>().into_iter().filter(|u| u.starts_with("rbxasset://reel/") && !place(u).is_some_and(|f| f.exists())).collect();
    let web = &reel_director::net::Web::default();
    let mut lost = Vec::new();
    for some in want.chunks(4) {
        let got: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = some.iter().map(|u| s.spawn(move || reel_director::tunes::supply(web, dir, u))).collect();
            jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
        });
        for (uri, r) in some.iter().zip(got) {
            match r {
                Some(Ok(bytes)) => put(uri, &bytes),
                Some(Err(e)) => lost.push(e),
                None => {}
            }
        }
    }
    lost
}

/// Puts the pictures a film is drawn with that Roblox doesn't have (surfaces
/// and sprites) into the engine's cache, under the numbers they go by.
/// Returns what couldn't be had.
pub fn supply_pictures(film: &reel_director::model::Project, dir: &std::path::Path) -> Vec<String> {
    use reel_director::textures;
    let cache = rustudio_core::assets::cache_dir().join("assets");
    let at = |n: u64| cache.join(format!("{n}_vlatest.bin"));
    let want: Vec<_> = textures::wanted(film).into_iter().filter(|p| !at(p.number).exists()).collect();
    if want.is_empty() {
        return vec![];
    }
    let got = textures::fetch_all(&reel_director::net::Web::default(), dir, &want);
    let mut lost = Vec::new();
    for (p, r) in want.iter().zip(got) {
        let part = cache.join(format!("{}.reel", p.number));
        let r = r.and_then(|b| std::fs::create_dir_all(&cache).and_then(|_| std::fs::write(&part, b)).and_then(|_| std::fs::rename(&part, at(p.number))).map_err(|e| e.to_string()));
        lost.extend(r.err());
    }
    for l in &lost {
        eprintln!("{l}");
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
