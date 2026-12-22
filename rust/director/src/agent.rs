//! The Animation Director: a NIM model given the story and the tools, kept at
//! it until the film passes its checks.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    mcp::{Rustudio, PREFIX},
    net::Http,
    tools::{offered, Studio},
    validate,
};

pub const NIM_URL: &str = "https://integrate.api.nvidia.com/v1";
/// Lists tool use, vision and a long context in NVIDIA's catalogue.
pub const DEFAULT_MODEL: &str = "moonshotai/kimi-k3.1-pro";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub url: String,
    pub key: String,
    pub model: String,
    /// Send preview pictures to the model.
    pub vision: bool,
    pub max_turns: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { url: NIM_URL.into(), key: String::new(), model: DEFAULT_MODEL.into(), vision: true, max_turns: 60 }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Says { text: String },
    Calls { tool: String, args: Value },
    Answered { tool: String, ok: bool, text: String },
    Waiting { why: String },
    Done { problems: Vec<String>, notes: Vec<String> },
}

const BRIEF: &str = r#"You direct Roblox machinima. You are given a story; you turn it into a film with the tools, using real Roblox avatars and real Roblox animations.

How to work:
1. Read list_environments, list_wardrobe and list_sounds once.
2. Break the story into scenes. Give every character who matters a look of their own with create_character. Use R15 unless asked otherwise. A face doesn't move: where someone's feelings change, give them another 'face' in that scene's cast.
3. For each scene, decide for every character what they are doing and feeling at each moment, then call search_animations for each different action or emotion. Choose by what the story needs: read the name, categories, length and loop of the results. Never use an id you haven't been given by a search.
4. Write each scene with write_scene. Fix every problem it reports.
5. Look at a few moments with capture_preview if it is offered. Fix what is wrong: someone out of frame, a back to the camera, an empty shot.
6. Call check, then finish.

Rules of the stage:
- A character does one full-body animation at a time. A walk made with moves gets its walk cycle by itself; add an animation for it only to change its style. While someone sits or walks, other animations play on their upper body.
- Places are marks of the set. Two people can't share one. Give people in conversation 4 to 6 studs between them and make them face each other.
- Walking covers about 6.5 studs a second, running 13. Leave time to arrive.
- Everyone on screen should have something to do. People react: when somebody enters, others look (a move with only 'facing'), laugh, whisper, wave.
- Stagger the starts of the same animation on several people by 0.2 to 0.7 s so they don't move as one.

Rules of the camera:
- Start a scene wide enough to show where we are, then come closer. Cut on an action or a line. A shot lasts 2 to 6 seconds.
- angle 0 looks at the subject's face, 180 at their back. 20 to 45 is flattering. Follow a walker with 'follow' and angle 20 to 40, or from behind with 160.
- Use close shots for feelings, a second subject for conversations, push_in for realisation, pull_out or crane_up for loneliness and endings.

Rules of time:
- Lines stay on screen about 0.35 s a word, 1.5 s at least, and don't overlap.
- Match mood, clock, sounds and effects to the feeling of the scene. Use fades between places, cuts within a moment.

Example. "The boy enters the classroom, everyone laughs at him, and he slowly walks toward an empty seat."
Boy starts at 'door' of the classroom; others at seat marks, one seat left empty. Wide static shot from the back as he comes in; the others turn to face him. Search 'laughing' and put a result on three of them, staggered. Close shot of the boy; search 'sad' for a short beat. Then he moves to the empty seat over a long duration, so slowly; follow shot; close shot as he sits; fade out."#;

fn trim(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "…" }
}

/// One request, patient with rate limits and hiccups.
fn chat(http: &dyn Http, cfg: &Config, body: &Value, on: &mut dyn FnMut(Event) -> bool) -> Result<Value, String> {
    let auth = format!("Bearer {}", cfg.key);
    let url = format!("{}/chat/completions", cfg.url.trim_end_matches('/'));
    let mut last = String::new();
    for wait in [0u64, 5, 15, 40] {
        if wait > 0 {
            if !on(Event::Waiting { why: format!("{last}; trying again in {wait}s") }) {
                return Err("stopped".into());
            }
            std::thread::sleep(Duration::from_secs(if cfg!(test) { 0 } else { wait }));
        }
        let r = match http.post(&url, &[("Authorization", &auth), ("Accept", "application/json")], body) {
            Ok(r) => r,
            Err(e) => {
                last = format!("NVIDIA NIM can't be reached ({e})");
                continue;
            }
        };
        match r.status {
            200 => return r.json(),
            401 | 403 => return Err("NVIDIA NIM refused the API key. Check it in Settings.".into()),
            404 => return Err(format!("NVIDIA NIM has no model called '{}' for this key", cfg.model)),
            408 | 429 | 500..=599 => last = format!("NVIDIA NIM is busy (HTTP {})", r.status),
            s => {
                let why = r.json().ok().and_then(|v| v["detail"].as_str().or(v["error"]["message"].as_str()).map(str::to_string));
                return Err(format!("NVIDIA NIM: HTTP {s} {}", trim(&why.unwrap_or_else(|| String::from_utf8_lossy(&r.body).into()), 300)));
            }
        }
    }
    Err(last)
}

/// Directs the story into `studio.project`. `on` hears each step and returns
/// false to stop. The project keeps whatever was done so far either way.
pub fn direct(cfg: &Config, studio: &mut Studio, rustudio: Option<&Rustudio>, story: &str, on: &mut dyn FnMut(Event) -> bool) -> Result<(), String> {
    if cfg.key.trim().is_empty() {
        return Err("Add your NVIDIA API key in Settings first.".into());
    }
    if story.trim().is_empty() {
        return Err("Write a story first.".into());
    }
    let http = studio.http.clone();
    studio.finished = false;
    studio.project.story = story.to_string();
    let mut tools: Vec<Value> = offered(&studio.permissions)
        .filter(|t| studio.engine.is_some() || !["capture_preview", "run_luau"].contains(&t.name))
        .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.about, "parameters": t.schema() } }))
        .collect();
    if let Some(r) = rustudio {
        tools.extend(r.tools(&*http)?);
    }
    let mut task = format!("The story:\n\n{}", story.trim());
    if !studio.project.scenes.is_empty() || !studio.project.characters.is_empty() {
        task += "\n\nThe project already has work in it; look at it with inspect_scene and keep the characters as they are.";
    }
    let mut messages = vec![json!({ "role": "system", "content": BRIEF }), json!({ "role": "user", "content": task })];
    let mut vision = cfg.vision;
    let mut nudges = 0;
    for _ in 0..cfg.max_turns {
        let body = json!({ "model": cfg.model, "messages": messages, "tools": tools, "tool_choice": "auto", "temperature": 0.6, "max_tokens": 16384 });
        let reply = match chat(&*http, cfg, &body, on) {
            // A model that can't take pictures says so with a 400: go on
            // without them.
            Err(e) if vision && e.contains("HTTP 4") && messages.iter().any(has_picture) => {
                vision = false;
                messages.retain(|m| !has_picture(m));
                continue;
            }
            r => r?,
        };
        let msg = reply["choices"][0]["message"].clone();
        if msg.is_null() {
            return Err("NVIDIA NIM sent an empty answer".into());
        }
        if let Some(t) = msg["content"].as_str().filter(|t| !t.trim().is_empty()) {
            if !on(Event::Says { text: trim(t.trim(), 600) }) {
                return Err("stopped".into());
            }
        }
        let calls = msg["tool_calls"].as_array().cloned().unwrap_or_default();
        let mut keep = msg.clone();
        if keep["content"].is_null() {
            keep["content"] = json!("");
        }
        messages.push(keep);
        if calls.is_empty() {
            if studio.finished {
                break;
            }
            nudges += 1;
            if nudges > 3 {
                break;
            }
            let report = validate::check(&studio.project, &studio.library);
            messages.push(json!({ "role": "user", "content": if report.problems.is_empty() { "The film is playable. Call finish, or improve it first.".to_string() } else { format!("The film isn't done. Use the tools to fix:\n{}", report.problems.join("\n")) } }));
            continue;
        }
        let mut pictures = Vec::new();
        for c in &calls {
            let name = c["function"]["name"].as_str().unwrap_or("").to_string();
            let raw = c["function"]["arguments"].as_str().map(str::to_string).unwrap_or_else(|| c["function"]["arguments"].to_string());
            let args: Result<Value, String> = if raw.trim().is_empty() { Ok(json!({})) } else { serde_json::from_str(&raw).map_err(|e| format!("the arguments aren't valid JSON: {e}")) };
            if !on(Event::Calls { tool: name.clone(), args: args.clone().unwrap_or(Value::Null) }) {
                return Err("stopped".into());
            }
            let result = args.and_then(|a| {
                if let (Some(r), true) = (rustudio, name.starts_with(PREFIX)) {
                    return r.call(&*http, &name, &a);
                }
                let o = studio.call(&name, &a)?;
                if let Some(png) = o.png {
                    pictures.push((a, png));
                }
                Ok(o.value.to_string())
            });
            let (ok, text) = match result {
                Ok(t) => (true, t),
                Err(e) => (false, format!("error: {e}")),
            };
            on(Event::Answered { tool: name, ok, text: trim(&text, 400) });
            messages.push(json!({ "role": "tool", "tool_call_id": c["id"], "content": trim(&text, 24000) }));
        }
        if vision && !pictures.is_empty() {
            use base64::Engine;
            let mut content = vec![json!({ "type": "text", "text": "The frames you asked for:" })];
            for (args, png) in pictures {
                content.push(json!({ "type": "text", "text": args.to_string() }));
                content.push(json!({ "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)) } }));
            }
            // Only the newest pictures: they are the bulk of a request.
            messages.retain(|m| !has_picture(m));
            messages.push(json!({ "role": "user", "content": content }));
        }
        if studio.finished {
            break;
        }
    }
    let r = validate::check(&studio.project, &studio.library);
    let playable = r.problems.is_empty();
    let first = r.problems.first().cloned();
    on(Event::Done { problems: r.problems, notes: r.notes });
    if playable { Ok(()) } else { Err(format!("The director stopped before the film was playable: {}", first.unwrap())) }
}

fn has_picture(m: &Value) -> bool {
    m["content"].as_array().is_some_and(|c| c.iter().any(|p| p["type"] == "image_url"))
}

/// The models a key can use, for the picker.
pub fn models(http: &dyn Http, url: &str) -> Result<Vec<Value>, String> {
    let r = http.get(&format!("{}/models", url.trim_end_matches('/')))?;
    if r.status != 200 {
        return Err(format!("NVIDIA NIM: HTTP {}", r.status));
    }
    Ok(r.json()?["data"].as_array().cloned().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile::tests::project, library::tests::library, model::Project, net::Response, tools::tests::Offline};
    use std::sync::{Arc, Mutex};

    /// Plays NIM: a fixed list of answers, and what it was sent.
    struct Script {
        answers: Mutex<Vec<(u16, Value)>>,
        seen: Mutex<Vec<Value>>,
    }
    impl Http for Script {
        fn get(&self, _: &str) -> Result<Response, String> {
            Err("no".into())
        }
        fn post(&self, url: &str, h: &[(&str, &str)], body: &Value) -> Result<Response, String> {
            assert!(url.ends_with("/chat/completions"));
            assert_eq!(h[0], ("Authorization", "Bearer k"));
            self.seen.lock().unwrap().push(body.clone());
            let (status, v) = self.answers.lock().unwrap().remove(0);
            Ok(Response { status, body: v.to_string().into_bytes() })
        }
    }

    fn calls(list: &[(&str, Value)]) -> (u16, Value) {
        let c: Vec<Value> = list.iter().enumerate().map(|(i, (n, a))| json!({ "id": format!("c{i}"), "type": "function", "function": { "name": n, "arguments": a.to_string() } })).collect();
        (200, json!({ "choices": [{ "message": { "role": "assistant", "content": null, "tool_calls": c } }] }))
    }

    #[test]
    fn a_story_becomes_a_film() {
        let scene = serde_json::to_value(&project().scenes[0]).unwrap();
        let mut wrong = scene.clone();
        wrong["moves"][0]["to"] = json!("the empty seat");
        for s in [&mut wrong] {
            s.as_object_mut().unwrap().remove("props");
        }
        let mut right = scene;
        right.as_object_mut().unwrap().remove("props");
        let nim = Arc::new(Script {
            answers: Mutex::new(vec![
                (429, json!({})),
                calls(&[("create_character", json!({ "id": "leo", "name": "Leo", "shirt": 607785314 })), ("create_character", json!({ "id": "mia", "name": "Mia" })), ("create_character", json!({ "id": "sam", "name": "Sam", "rig": "R6" }))]),
                calls(&[("search_animations", json!({ "query": "laughing", "rig": "R15" }))]),
                calls(&[("write_scene", wrong)]),
                calls(&[("finish", json!({}))]),
                calls(&[("write_scene", right)]),
                (200, json!({ "choices": [{ "message": { "role": "assistant", "content": "All done." } }] })),
                calls(&[("finish", json!({}))]),
            ]),
            seen: Mutex::new(vec![]),
        });
        let mut s = Studio::new(Project::default(), library(), std::env::temp_dir(), nim.clone(), Arc::new(Offline));
        let cfg = Config { key: "k".into(), ..Default::default() };
        let mut log = Vec::new();
        direct(&cfg, &mut s, None, "The boy enters the classroom, everyone laughs.", &mut |e| {
            log.push(e);
            true
        })
        .unwrap();
        assert!(s.finished && s.project.scenes.len() == 1 && s.project.characters.len() == 3);
        let seen = nim.seen.lock().unwrap();
        let tool_says = |turn: usize| seen[turn]["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().to_string();
        assert!(tool_says(3).contains("10714350889"), "search results reach the model");
        assert!(tool_says(4).contains("is not a mark of classroom"), "the slip is explained");
        assert!(tool_says(5).contains("not yet"), "finish is refused");
        assert!(!seen[0]["tools"].to_string().contains("capture_preview"), "nothing it can't do is offered");
        assert!(log.iter().any(|e| matches!(e, Event::Waiting { .. })));
    }

    #[test]
    fn a_bad_key_says_so() {
        let nim = Arc::new(Script { answers: Mutex::new(vec![(401, json!({}))]), seen: Mutex::new(vec![]) });
        let mut s = Studio::new(Project::default(), library(), std::env::temp_dir(), nim, Arc::new(Offline));
        let cfg = Config { key: "k".into(), ..Default::default() };
        assert!(direct(&cfg, &mut s, None, "x", &mut |_| true).unwrap_err().contains("API key"));
        assert!(direct(&Config::default(), &mut s, None, "x", &mut |_| true).unwrap_err().contains("Settings"));
    }
}
