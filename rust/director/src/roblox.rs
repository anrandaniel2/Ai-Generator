//! Finding animations and models on Roblox: public search endpoints for
//! names and creators, asset delivery for files. A refusal is recorded as
//! `Access::SignIn` and never worked around.

use std::time::Duration;

use serde_json::Value;

use crate::{
    clip::{self, Found},
    library::{Access, AnimationEntry, Library},
    net::{encode, Assets, Http},
};

/// GET with a short back-off when Roblox asks to slow down.
fn get(http: &dyn Http, url: &str) -> Result<Value, String> {
    for wait in [2u64, 6, 15, 0] {
        let r = http.get(url)?;
        match r.status {
            200 => return r.json(),
            429 if wait > 0 => std::thread::sleep(Duration::from_secs(wait)),
            s => return Err(format!("Roblox answered HTTP {s}")),
        }
    }
    Err("Roblox is limiting requests; try again in a minute".into())
}

/// Name and creator of an asset.
pub fn details(http: &dyn Http, id: u64) -> Result<AnimationEntry, String> {
    let d = get(http, &format!("https://economy.roblox.com/v2/assets/{id}/details"))?;
    Ok(AnimationEntry {
        id,
        name: d["Name"].as_str().unwrap_or("Animation").to_string(),
        creator: d["Creator"]["Name"].as_str().unwrap_or("").to_string(),
        creator_id: d["Creator"]["CreatorTargetId"].as_u64().unwrap_or(0),
        description: d["Description"].as_str().unwrap_or("").chars().take(200).collect(),
        source: "creator store".into(),
        ..Default::default()
    })
}

/// Creator Store animations for a keyword (24 is Roblox's Animation type).
pub fn search_store(http: &dyn Http, keyword: &str, limit: usize) -> Result<Vec<AnimationEntry>, String> {
    let url = format!(
        "https://apis.roblox.com/toolbox-service/v1/marketplace/24?limit={}&includeOnlyVerifiedCreators=false&keyword={}",
        limit.clamp(1, 30),
        encode(keyword)
    );
    let found = get(http, &url)?;
    let ids: Vec<u64> = found["data"].as_array().into_iter().flatten().filter_map(|d| d["id"].as_u64()).take(limit).collect();
    let mut out = Vec::new();
    for id in ids {
        let mut e = match details(http, id) {
            Ok(e) => e,
            // (the store listed it; its name can come later)
            Err(_) => AnimationEntry { id, name: format!("Animation {id}"), source: "creator store".into(), ..Default::default() },
        };
        e.keywords.push(keyword.to_string());
        out.push(e);
    }
    Ok(out)
}

/// Roblox's own emotes, a page at a time.
pub fn search_emotes(http: &dyn Http, keyword: &str, cursor: &str) -> Result<(Vec<AnimationEntry>, String), String> {
    let mut url = "https://catalog.roblox.com/v1/search/items/details?Category=12&Subcategory=39&Limit=30&CreatorTargetId=1&CreatorType=1".to_string();
    if !keyword.is_empty() {
        url += &format!("&Keyword={}", encode(keyword));
    }
    if !cursor.is_empty() {
        url += &format!("&Cursor={}", encode(cursor));
    }
    let page = get(http, &url)?;
    let list = page["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            Some(AnimationEntry {
                item_id: d["id"].as_u64()?,
                name: d["name"].as_str()?.to_string(),
                creator: d["creatorName"].as_str().unwrap_or("Roblox").to_string(),
                creator_id: d["creatorTargetId"].as_u64().unwrap_or(1),
                description: d["description"].as_str().unwrap_or("").chars().take(200).collect(),
                source: "emote".into(),
                ..Default::default()
            })
        })
        .collect();
    Ok((list, page["nextPageCursor"].as_str().unwrap_or("").to_string()))
}

/// Preview pictures for asset IDs.
pub fn thumbnails(http: &dyn Http, ids: &[u64]) -> Result<Vec<(u64, String)>, String> {
    let list = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    let r = get(http, &format!("https://thumbnails.roblox.com/v1/assets?assetIds={list}&size=150x150&format=Png"))?;
    Ok(r["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| Some((d["targetId"].as_u64()?, d["imageUrl"].as_str()?.to_string())))
        .collect())
}

/// Reads an entry's file: resolves emotes to the clip inside, and fills in
/// rig, duration, loop, priority and joints from the keyframes.
pub fn inspect(assets: &dyn Assets, mut e: AnimationEntry) -> Vec<AnimationEntry> {
    let start = if e.id != 0 { e.id } else { e.item_id };
    let bytes = match assets.fetch(start) {
        Ok(b) => b,
        Err(_) => {
            e.id = start;
            e.access = Access::SignIn;
            return vec![e];
        }
    };
    let Ok(dom) = clip::read_dom(&bytes) else {
        e.id = start;
        return vec![e];
    };
    let mut out: Vec<AnimationEntry> = Vec::new();
    let found = clip::find(&dom);
    let links = found.iter().filter(|f| matches!(f, Found::Link { .. })).count();
    for f in found {
        match f {
            Found::Clip { info, .. } => {
                let mut c = e.clone();
                c.id = start;
                c.info = info;
                c.access = Access::Available;
                out.push(c);
                break;
            }
            Found::Link { name, id } => {
                if out.iter().any(|o| o.id == id) {
                    continue;
                }
                let mut c = e.clone();
                c.id = id;
                c.item_id = start;
                if links > 1 {
                    c.name = format!("{} ({name})", e.name);
                }
                match assets.fetch(id).ok().and_then(|b| clip::read_dom(&b).ok()) {
                    Some(inner) => {
                        for g in clip::find(&inner) {
                            if let Found::Clip { info, .. } = g {
                                c.info = info;
                                c.access = Access::Available;
                                break;
                            }
                        }
                    }
                    None => c.access = Access::SignIn,
                }
                out.push(c);
            }
        }
    }
    if out.is_empty() {
        e.id = start;
        out.push(e);
    }
    out
}

/// Searches online, reads what may be read, and adds it all to the library.
pub fn discover(http: &dyn Http, assets: &dyn Assets, lib: &mut Library, text: &str, limit: usize) -> Result<Vec<u64>, String> {
    let mut found = Vec::new();
    if let Ok(id) = text.trim().parse::<u64>() {
        found.push(details(http, id)?);
    } else {
        let emotes = search_emotes(http, text, "").map(|p| p.0);
        let store = search_store(http, text, limit);
        if let (Err(e), Err(_)) = (&store, &emotes) {
            return Err(e.clone());
        }
        found.extend(emotes.unwrap_or_default().into_iter().take(limit));
        found.extend(store.unwrap_or_default());
    }
    let mut ids = Vec::new();
    for e in found {
        for mut e in inspect(assets, e) {
            e.keywords.push(text.to_lowercase());
            e.keywords.dedup();
            e.categorise();
            ids.push(e.id);
            lib.merge(e);
        }
    }
    Ok(ids)
}

/// Free audio on the Creator Store: id, title, artist and length of each.
pub fn search_audio(http: &dyn Http, text: &str, limit: usize) -> Result<Vec<Value>, String> {
    const API: &str = "https://apis.roblox.com/toolbox-service/v1";
    let v = get(http, &format!("{API}/marketplace/3?limit={}&keyword={}", limit.clamp(1, 30), encode(text)))?;
    let ids: Vec<String> = v["data"].as_array().into_iter().flatten().filter_map(|d| d["id"].as_u64()).map(|i| i.to_string()).collect();
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let v = get(http, &format!("{API}/items/details?assetIds={}", ids.join(",")))?;
    Ok(v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let a = &d["asset"];
            Some(serde_json::json!({
                "sound": format!("asset:{}", a["id"].as_u64()?), "title": a["name"], "seconds": a["duration"],
                "kind": a["audioDetails"]["audioType"], "artist": a["audioDetails"]["artist"], "genre": a["audioDetails"]["musicGenre"], "creator": d["creator"]["name"]
            }))
        })
        .collect())
}

/// Animations inside a user's own .rbxm/.rbxmx/.rbxl/.rbxlx file. Local clips
/// get IDs of their own, from the file's name and their place in it.
pub fn from_file(file: &str, bytes: &[u8]) -> Result<Vec<AnimationEntry>, String> {
    let dom = clip::read_dom(bytes)?;
    let mut out = Vec::new();
    for (n, f) in clip::find(&dom).into_iter().enumerate() {
        let mut e = AnimationEntry { source: "file".into(), creator: "You".into(), file: file.into(), ..Default::default() };
        match f {
            Found::Clip { name, info, .. } => {
                e.id = local_id(file, n);
                e.name = name;
                e.info = info;
                e.access = Access::Available;
            }
            Found::Link { name, id } => {
                e.id = id;
                e.name = name;
                e.file.clear();
            }
        }
        e.categorise();
        out.push(e);
    }
    if out.is_empty() {
        return Err("no animations in that file".into());
    }
    Ok(out)
}

/// Above every Roblox asset ID in use, and exact as a JSON number.
pub const LOCAL_IDS: u64 = 1 << 52;

fn local_id(file: &str, n: usize) -> u64 {
    let h = file.bytes().chain(n.to_le_bytes()).fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    LOCAL_IDS | (h & ((1 << 40) - 1))
}

/// Free models by keyword, with whether each may be downloaded.
pub fn search_models(http: &dyn Http, keyword: &str, limit: usize) -> Result<Vec<Value>, String> {
    let url = format!(
        "https://apis.roblox.com/toolbox-service/v2/assets:search?searchCategoryType=Model&query={}&maxPageSize={}",
        encode(keyword),
        limit.clamp(1, 20)
    );
    let r = get(http, &url)?;
    let list = r["creatorStoreAssets"].as_array().or(r["data"].as_array()).cloned().unwrap_or_default();
    Ok(list
        .iter()
        .filter_map(|a| {
            let id = a["asset"]["id"].as_u64().or(a["id"].as_u64())?;
            Some(serde_json::json!({
                "id": id,
                "name": a["asset"]["name"].as_str().unwrap_or(""),
                "creator": a["creator"]["name"].as_str().unwrap_or(""),
            }))
        })
        .collect())
}

/// The avatar catalogue, paid items too: what is for a slot, or bundles.
pub fn search_catalog(http: &dyn Http, keyword: &str, kind: &str, place: (u32, u32)) -> Result<Vec<Value>, String> {
    const AT: &str = "https://catalog.roblox.com";
    let read = |r: Value| -> Vec<Value> { r["data"].as_array().into_iter().flatten().map(found).filter(|v| if crate::avatar::slot(kind).is_some() { v["slot"] == kind } else { v["bundle"] == true }).collect() };
    match get(http, &format!("{AT}/v1/search/items/details?Keyword={}&Category={}&Subcategory={}&Limit=30", encode(keyword), place.0, place.1)) {
        Ok(r) => Ok(read(r)),
        // The newer address has a limit of its own, but doesn't know kinds.
        Err(e) => get(http, &format!("{AT}/v2/search/items/details?Keyword={}&Limit=120", encode(&format!("{keyword} {}", kind.replace('_', " "))))).ok().map(read).filter(|l| !l.is_empty()).ok_or(e),
    }
}

fn found(d: &Value) -> Value {
    let mut v = serde_json::json!({ "id": d["id"], "name": d["name"], "price": d["price"].as_u64().unwrap_or(0), "by": d["creatorName"] });
    if d["itemType"] == "Bundle" {
        let has: Vec<&str> = d["bundledItems"].as_array().into_iter().flatten().filter(|i| i["type"] == "Asset").filter_map(|i| i["assetType"].as_u64().and_then(crate::avatar::slot_of)).collect();
        v["bundle"] = true.into();
        v["has"] = has.into();
    } else if let Some(s) = d["assetType"].as_u64().and_then(crate::avatar::slot_of) {
        v["slot"] = s.into();
    }
    v
}

/// A bundle's name, and its items by id, name and asset type.
pub fn bundle(http: &dyn Http, id: u64) -> Result<(String, Vec<(u64, String, u64)>), String> {
    let d = get(http, &format!("https://catalog.roblox.com/v1/bundles/{id}/details"))?;
    let items = d["items"].as_array().into_iter().flatten().filter(|i| i["type"] == "Asset").filter_map(|i| Some((i["id"].as_u64()?, i["name"].as_str().unwrap_or("").to_string(), i["assetType"].as_u64()?))).collect();
    Ok((d["name"].as_str().unwrap_or("bundle").to_string(), items))
}

/// A catalogue item's name and asset type.
pub fn item(http: &dyn Http, id: u64) -> Result<(String, u64), String> {
    let d = get(http, &format!("https://economy.roblox.com/v2/assets/{id}/details"))?;
    Ok((d["Name"].as_str().unwrap_or("").to_string(), d["AssetTypeId"].as_u64().ok_or("Roblox doesn't say what it is")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Rig;
    use rbx_dom_weak::{types::ContentId, InstanceBuilder, WeakDom};
    use std::sync::Arc;

    #[test]
    fn the_catalogue_is_searched_by_kind() {
        struct Shop;
        impl Http for Shop {
            fn get(&self, url: &str) -> Result<crate::net::Response, String> {
                let old = url.contains("/v1/");
                let list = serde_json::json!({ "data": [
                    { "id": 1, "itemType": "Asset", "assetType": 46, "name": "Red Cape", "price": 140, "creatorName": "A" },
                    { "id": 2, "itemType": "Asset", "assetType": 8, "name": "Red Hat" },
                    { "id": 3, "itemType": "Bundle", "name": "Red Knight", "price": 300, "bundledItems": [{ "id": 9, "type": "Asset", "assetType": 27 }, { "id": 8, "type": "UserOutfit" }] }
                ] });
                Ok(crate::net::Response { status: if old && url.contains("Subcategory=37") { 404 } else { 200 }, body: list.to_string().into_bytes(), ..Default::default() })
            }
            fn post(&self, _: &str, _: &[(&str, &str)], _: &Value) -> Result<crate::net::Response, String> {
                Err("offline".into())
            }
        }
        let capes = search_catalog(&Shop, "red", "back", (11, 25)).unwrap();
        assert_eq!((capes.len(), &capes[0]["price"], &capes[0]["slot"]), (1, &serde_json::json!(140), &serde_json::json!("back")));
        let bodies = search_catalog(&Shop, "red", "body", (18, 37)).unwrap();
        assert_eq!((bodies.len(), &bodies[0]["has"]), (1, &serde_json::json!(["torso"])));
    }

    struct Shelf;
    impl Assets for Shelf {
        fn fetch(&self, id: u64) -> Result<Arc<Vec<u8>>, String> {
            match id {
                1 => {
                    let a = InstanceBuilder::new("Animation").with_name("Haha").with_property("AnimationId", ContentId::from("rbxassetid://2"));
                    Ok(Arc::new(clip::tests::bytes(&WeakDom::new(InstanceBuilder::new("DataModel").with_child(a)))))
                }
                2 => Ok(Arc::new(clip::tests::bytes(&clip::tests::sample(Rig::R15)))),
                _ => Err("HTTP 403".into()),
            }
        }
    }

    #[test]
    fn an_emote_resolves_to_its_clip() {
        let e = AnimationEntry { item_id: 1, name: "Haha".into(), source: "emote".into(), ..Default::default() };
        let got = inspect(&Shelf, e);
        assert_eq!((got[0].id, got[0].item_id, got[0].access), (2, 1, Access::Available));
        assert_eq!(got[0].info.duration, 1.25);
    }

    #[test]
    fn a_refusal_keeps_the_metadata() {
        let e = AnimationEntry { id: 7, name: "Private".into(), ..Default::default() };
        let got = inspect(&Shelf, e);
        assert_eq!((got[0].name.as_str(), got[0].access), ("Private", Access::SignIn));
    }

    #[test]
    fn local_files() {
        let got = from_file("mine.rbxm", &clip::tests::bytes(&clip::tests::sample(Rig::R6))).unwrap();
        assert!(got[0].id >= LOCAL_IDS && got[0].categories.contains(&"custom".to_string()));
        assert!(from_file("x", b"nope").is_err());
    }
}
