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

/// Asset files through Rustudio's loader: its disk cache, then Roblox with
/// the signed-in session when there is one. Refusals stay refusals.
pub struct EngineAssets;

impl reel_director::net::Assets for EngineAssets {
    fn fetch(&self, id: u64) -> Result<std::sync::Arc<Vec<u8>>, String> {
        rustudio_core::assets::content_blocking(&format!("rbxassetid://{id}"))
    }
}
