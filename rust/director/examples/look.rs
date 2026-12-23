use reel_director::{net::Web, web::{Browser, Search}};
use std::sync::Arc;
fn main() {
    let b = Browser::new(Arc::new(Web::default()), Search::default());
    for q in ["how to stage a school play", "Roblox animation priority Action4", "weather in Laval Quebec"] {
        println!("{q}: {:#}", b.search(q, 6, "", 2).unwrap_or_else(|e| e.into()));
    }
}
