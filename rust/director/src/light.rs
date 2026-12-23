//! The light and the sky of a scene. A scene's hour and mood give it a look;
//! any setting here goes on top of it, held or keyframed. Each is one
//! property of Roblox's Lighting or of something in it.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::{model::*, textures};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Number(f32, f32),
    Color,
    Switch,
    /// `default` or a sky of the project.
    Sky,
}
use Kind::*;

/// Name, class, property, what it takes, what it does.
pub const SETTINGS: &[(&str, &str, &str, Kind, &str)] = &[
    ("clock", "Lighting", "ClockTime", Number(0.0, 24.0), "the hour, where the sun or moon stands"),
    ("latitude", "Lighting", "GeographicLatitude", Number(-90.0, 90.0), "turns the sun's path, so from which side it shines"),
    ("brightness", "Lighting", "Brightness", Number(0.0, 10.0), "of the sun or moon; about 2.4 by day"),
    ("exposure", "Lighting", "ExposureCompensation", Number(-3.0, 3.0), "of the whole picture"),
    ("ambient", "Lighting", "Ambient", Color, "light in rooms and shadows"),
    ("outdoor_ambient", "Lighting", "OutdoorAmbient", Color, "light in the shade outdoors"),
    ("sun_color", "Lighting", "ColorShift_Top", Color, "tint of what the sun reaches"),
    ("shade_color", "Lighting", "ColorShift_Bottom", Color, "tint of what it doesn't"),
    ("shadows", "Lighting", "GlobalShadows", Switch, "whether the sun throws shadows"),
    ("shadow_softness", "Lighting", "ShadowSoftness", Number(0.0, 1.0), "0 crisp, 1 blurred"),
    ("sky_light", "Lighting", "EnvironmentDiffuseScale", Number(0.0, 1.0), "how much the sky lights things"),
    ("reflections", "Lighting", "EnvironmentSpecularScale", Number(0.0, 1.0), "how much things mirror the sky"),
    ("sky", "Sky", "*", Sky, "'default' or the id of an imported sky"),
    ("sky_turn", "Sky", "SkyboxOrientation", Number(-3600.0, 3600.0), "degrees the sky is turned"),
    ("stars", "Sky", "StarCount", Number(0.0, 5000.0), "3000 is usual"),
    ("sun_and_moon", "Sky", "CelestialBodiesShown", Switch, "whether they are seen"),
    ("sun_size", "Sky", "SunAngularSize", Number(0.0, 60.0), "21 is usual"),
    ("moon_size", "Sky", "MoonAngularSize", Number(0.0, 60.0), "11 is usual"),
    ("fog", "Atmosphere", "Density", Number(0.0, 1.0), "0.28 is clear, 0.5 misty, 0.8 thick"),
    ("fog_color", "Atmosphere", "Color", Color, "of the air"),
    ("fog_far_color", "Atmosphere", "Decay", Color, "of the air away from the sun"),
    ("haze", "Atmosphere", "Haze", Number(0.0, 10.0), "how far the horizon blurs"),
    ("glare", "Atmosphere", "Glare", Number(0.0, 10.0), "glow around the sun; needs haze"),
    ("horizon", "Atmosphere", "Offset", Number(0.0, 1.0), "how much things show against the sky"),
    ("clouds", "Clouds", "Cover", Number(0.0, 1.0), "0 none, 0.5 some, 0.9 overcast"),
    ("cloud_density", "Clouds", "Density", Number(0.0, 1.0), "thin to heavy"),
    ("cloud_color", "Clouds", "Color", Color, "of the clouds"),
    ("bloom", "BloomEffect", "Intensity", Number(0.0, 4.0), "glow around bright things"),
    ("bloom_size", "BloomEffect", "Size", Number(0.0, 56.0), "how far it glows"),
    ("bloom_threshold", "BloomEffect", "Threshold", Number(0.0, 4.0), "how bright it must be to glow"),
    ("rays", "SunRaysEffect", "Intensity", Number(0.0, 1.0), "beams from the sun"),
    ("ray_spread", "SunRaysEffect", "Spread", Number(0.0, 1.0), "how wide they are"),
    ("blur", "BlurEffect", "Size", Number(0.0, 56.0), "blurs the whole picture"),
    ("blur_far", "DepthOfFieldEffect", "FarIntensity", Number(0.0, 1.0), "blurs what is behind the focus"),
    ("blur_near", "DepthOfFieldEffect", "NearIntensity", Number(0.0, 1.0), "blurs what is before it"),
    ("focus", "DepthOfFieldEffect", "FocusDistance", Number(0.0, 500.0), "studs from the camera; left out, the shot's subject"),
    ("focus_range", "DepthOfFieldEffect", "InFocusRadius", Number(0.0, 500.0), "studs around the focus that stay sharp"),
    ("picture_brightness", "ColorCorrectionEffect", "Brightness", Number(-1.0, 1.0), "0 is as it is"),
    ("contrast", "ColorCorrectionEffect", "Contrast", Number(-1.0, 2.0), "0 is as it is"),
    ("saturation", "ColorCorrectionEffect", "Saturation", Number(-1.0, 2.0), "-1 is black and white"),
    ("tint", "ColorCorrectionEffect", "TintColor", Color, "over the whole picture"),
];

pub fn names() -> String {
    SETTINGS.iter().map(|s| s.0).collect::<Vec<_>>().join(", ")
}

/// Every setting with what it takes, for whoever asks.
pub fn guide() -> Value {
    SETTINGS
        .iter()
        .map(|s| {
            let takes = match s.3 {
                Number(a, b) => json!([a, b]),
                Color => json!("[r,g,b] 0-255"),
                Switch => json!("true or false"),
                Sky => json!("text"),
            };
            json!({ "name": s.0, "takes": takes, "about": s.4 })
        })
        .collect()
}

/// A project's skies; they are kept with its textures.
pub fn skies(project: &Project) -> impl Iterator<Item = &Texture> {
    project.textures.iter().filter(|t| textures::is_sky(t))
}

/// `[class, property, value]` as the film's script takes it, or what is wrong.
pub fn plain(project: &Project, name: &str, v: &Setting) -> Result<Value, String> {
    let Some((_, class, prop, kind, _)) = SETTINGS.iter().find(|s| s.0 == name) else {
        return Err(format!("no light setting called '{name}'; there is: {}", names()));
    };
    let value = match (kind, v) {
        (Number(a, b), Setting::Number(n)) if n.is_finite() => json!(n.clamp(*a, *b)),
        (Color, Setting::Color(c)) => json!(c),
        (Switch, Setting::On(b)) => json!(b),
        (Sky, Setting::Text(id)) if id == "default" => json!({}),
        (Sky, Setting::Text(id)) => {
            let Some(t) = skies(project).find(|t| t.id == *id) else {
                let has = skies(project).map(|t| t.id.as_str()).collect::<Vec<_>>().join(", ");
                return Err(format!("no sky '{id}' in this project{}; search_skies finds them and import_sky brings them in", if has.is_empty() { String::new() } else { format!(" (it has {has})") }));
            };
            textures::FACES.iter().map(|f| (format!("Skybox{f}"), json!(format!("rbxassetid://{}", textures::number(&t.id, f))))).collect::<serde_json::Map<_, _>>().into()
        }
        (Number(a, b), _) => return Err(format!("'{name}' takes a number from {a} to {b}")),
        (Color, _) => return Err(format!("'{name}' takes a colour like [255, 200, 150]")),
        (Switch, _) => return Err(format!("'{name}' takes true or false")),
        (Sky, _) => return Err(format!("'{name}' takes 'default' or the id of an imported sky")),
    };
    Ok(json!([class, prop, value]))
}

/// All of a scene's settings, and what is wrong with the others.
pub fn all(project: &Project, light: &BTreeMap<String, Setting>) -> (BTreeMap<String, Value>, Vec<String>) {
    let (mut out, mut wrong) = (BTreeMap::new(), Vec::new());
    for (k, v) in light {
        match plain(project, k, v) {
            Ok(v) => {
                out.insert(k.clone(), v);
            }
            Err(e) => wrong.push(e),
        }
    }
    (out, wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_checked() {
        let p = Project::default();
        let light: BTreeMap<String, Setting> = serde_json::from_value(json!({ "clock": 30, "tint": [255, 0, 0], "sky": "mars", "shadows": false, "sun": 1, "fog": [1, 2, 3] })).unwrap();
        let (got, wrong) = all(&p, &light);
        assert_eq!(got["clock"], json!(["Lighting", "ClockTime", 24.0]));
        assert_eq!(got["tint"][2], json!([255, 0, 0]));
        assert_eq!(got["shadows"][2], json!(false));
        assert_eq!(wrong.len(), 3, "{wrong:?}");
    }
}
