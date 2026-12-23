//! Looks into packs of Roblox effects: what is in them and whether their
//! pictures can be had without signing in.
//!   cargo run -p reel-director --example vfx -- OUT.json

use std::collections::{BTreeMap, BTreeSet};

use rbx_dom_weak::{types::Ref, WeakDom};
use reel_director::{clip, net::{Http, Web}, vfx};
use serde_json::{json, Value};

const PACKS: &[(&str, &str)] = &[
    ("kanzero", "https://raw.githubusercontent.com/KanzeroG/roblox-vfx-animation/e4c2743f44f079d11f43bf839d8dfd4d4e317644/assets/VfxPack.rbxm"),
    ("combat", "https://raw.githubusercontent.com/imafreakandyalldontknowit67/steal-a-template/9088ddec03d0c9ae6f55fd2953e8b7e971119413/packs/effects/100-combat-vfx-pack-1/100%2B%20Combat%20VFX%20Pack%20(1).rbxm"),
    ("pds", "https://raw.githubusercontent.com/imafreakandyalldontknowit67/steal-a-template/9088ddec03d0c9ae6f55fd2953e8b7e971119413/packs/effects/pds-particles-models-kit/particle%20and%20model%20kit.rbxm"),
];

fn tree(dom: &WeakDom, r: Ref, deep: usize) {
    let i = dom.get_by_ref(r).unwrap();
    let n = vfx::count(dom, r);
    if deep > 5 || n == 0 {
        return;
    }
    println!("{}{} '{}' {n}", "  ".repeat(deep), i.class, i.name);
    for c in i.children().iter().take(130) {
        tree(dom, *c, deep + 1);
    }
}

fn main() {
    let web = Web::default();
    let mut out: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (name, url) in PACKS {
        println!("## {name}");
        let r = web.get(url).unwrap();
        println!("HTTP {} {}", r.status, r.body.len());
        if r.status != 200 {
            continue;
        }
        let dom = clip::read_dom(&r.body).unwrap();
        tree(&dom, dom.root_ref(), 0);
        for (n, s) in vfx::read(&r.body).unwrap() {
            out.entry(name.to_string()).or_default().push(json!([n, s]));
        }
    }
    let text = serde_json::to_string(&out).unwrap();
    let ids: BTreeSet<u64> = text.split("\"Texture\":\"").skip(1).filter_map(|t| t.split('"').next()?.rsplit(['/', '=']).next()?.parse().ok()).collect();
    println!("## textures {}", ids.len());
    let mut refused = Vec::new();
    for id in &ids {
        let r = web.get(&format!("https://assetdelivery.roblox.com/v1/asset?id={id}"));
        let ok = r.as_ref().is_ok_and(|r| r.status == 200);
        if !ok {
            refused.push(*id);
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    println!("refused {}: {refused:?}", refused.len());
    out.insert("refused".into(), refused.iter().map(|r| json!(r)).collect());
    std::fs::write(std::env::args().nth(1).unwrap(), serde_json::to_string(&out).unwrap()).unwrap();
}
//
