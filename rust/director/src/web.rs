//! Searching and reading the web. Without a key several search engines are
//! asked at once and their answers brought together, as Aether does it (MIT,
//! see third_party/aether); with one, a search API is asked first.

use std::collections::HashSet;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::net::{encode, Http, Request};

/// Search APIs a key can be given for, and where to get one.
pub const SERVICES: &[(&str, &str)] = &[("brave", "Brave Search"), ("tavily", "Tavily"), ("serper", "Serper (Google)"), ("exa", "Exa")];

const AGENT: &str = "Mozilla/5.0 (Linux; Android 15; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";
const PAGE: u64 = 4 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub text: String,
}

#[derive(Clone, Default)]
pub struct Search {
    /// One of `SERVICES`, or empty for the free engines alone.
    pub service: String,
    pub key: String,
}

#[derive(Default)]
struct Memory {
    pages: Vec<(Instant, String, (String, String))>,
    searches: Vec<(Instant, String, Vec<Hit>)>,
}

pub struct Browser {
    http: Arc<dyn Http>,
    search: Search,
    memory: Mutex<Memory>,
    /// Refuses addresses inside the user's own network.
    guard: fn(&str) -> Result<(), String>,
}

// Reading HTML ---------------------------------------------------------------

/// Text with the entities of HTML turned into characters.
fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        let c = end.and_then(|e| {
            let name = &rest[1..e];
            if let Some(n) = name.strip_prefix('#') {
                return char::from_u32(n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?);
            }
            Some(match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" | "rsquo" | "lsquo" => '\'',
                "nbsp" | "ensp" | "emsp" | "thinsp" => ' ',
                "ndash" => '–',
                "mdash" => '—',
                "hellip" => '…',
                "ldquo" | "rdquo" => '"',
                "copy" => '©',
                "middot" => '·',
                "bull" => '•',
                "times" => '×',
                "deg" => '°',
                "eacute" => 'é',
                _ => return None,
            })
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// Finds without minding the case of ASCII letters.
fn find(s: &str, what: &str, from: usize) -> Option<usize> {
    let (b, w) = (s.as_bytes(), what.as_bytes());
    (from..(b.len() + 1).saturating_sub(w.len())).find(|&i| b[i..i + w.len()].eq_ignore_ascii_case(w))
}

/// Where the tag that starts at `k` is over; a `>` in quotes doesn't count.
fn tag_end(html: &str, k: usize) -> usize {
    let mut quote = 0;
    for (i, c) in html.as_bytes()[k..].iter().enumerate().take(20_000) {
        match c {
            b'>' if quote == 0 => return k + i + 1,
            b'"' | b'\'' if quote == 0 && html.as_bytes()[k + i - 1] == b'=' => quote = *c,
            _ if *c == quote => quote = 0,
            _ => {}
        }
    }
    html[k..].find('>').map_or(html.len(), |e| k + e + 1)
}

/// What a person would read on a page: title and text.
pub fn readable(html: &str) -> (String, String) {
    const HIDDEN: &[&str] = &["script", "style", "noscript", "svg", "template", "iframe", "head"];
    const BLOCKS: &[&str] = &["p", "div", "br", "li", "ul", "ol", "tr", "table", "h1", "h2", "h3", "h4", "h5", "h6", "section", "article", "header", "footer", "nav", "main", "blockquote", "pre", "hr", "dt", "dd", "figcaption", "option", "button"];
    let title = between(html, "<title", "</title>").map(|t| line(&entities(t))).unwrap_or_default();
    let mut out = String::new();
    let mut i = 0;
    while let Some(k) = html[i..].find('<').map(|k| i + k) {
        out.push_str(&html[i..k]);
        if html[k..].starts_with("<!--") {
            i = html[k..].find("-->").map_or(html.len(), |e| k + e + 3);
            continue;
        }
        let name: String = html[k + 1..].trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
        if name.is_empty() && !html[k + 1..].starts_with(['/', '!', '?']) {
            out.push('<');
            i = k + 1;
            continue;
        }
        let close = html[k + 1..].starts_with('/');
        i = tag_end(html, k);
        if !close && HIDDEN.contains(&name.as_str()) {
            i = find(html, &format!("</{name}"), i).unwrap_or(if name == "head" { i } else { html.len() });
        } else if BLOCKS.contains(&name.as_str()) {
            out.push('\n');
            if !close && name.len() == 2 && name.starts_with('h') && name != "hr" {
                out.push_str("## ");
            } else if !close && name == "li" {
                out.push_str("- ");
            }
        } else if name == "td" || name == "th" {
            out.push(' ');
        }
    }
    out.push_str(&html[i.min(html.len())..]);
    let text = entities(&out);
    let mut lines: Vec<String> = Vec::new();
    for l in text.lines().map(line).filter(|l| !l.is_empty() && l != "-" && l != "##") {
        if lines.last() != Some(&l) {
            lines.push(l);
        }
    }
    (title, lines.join("\n"))
}

fn line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text without its tags, on one line.
fn plain(html: &str) -> String {
    line(&readable(html).1).trim_start_matches("## ").to_string()
}

/// What stands within an element that starts with `open`.
fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let a = find(s, open, 0)?;
    let a = a + s[a..].find('>')? + 1;
    Some(&s[a..find(s, close, a)?])
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let a = tag.find(&format!("{name}=\""))? + name.len() + 2;
    Some(entities(&tag[a..a + tag[a..].find('"')?]))
}

/// Every link in a piece of a page: address and what it holds.
fn links(s: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for part in s.split("<a ").skip(1) {
        let Some(e) = part.find('>') else { continue };
        if let Some(url) = attribute(&part[..e], "href") {
            out.push((url, part[..e].to_string(), part[e + 1..].split("</a>").next().unwrap_or("").to_string()));
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn field(url: &str, name: &str) -> Option<String> {
    let q = url.split_once('?')?.1;
    q.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).map(|v| unescape(&v.replace('+', " ")))
}

// Search engines -------------------------------------------------------------

const BRAVE: &str = "https://search.brave.com";
pub const ENGINES: &[&str] = &["duckduckgo", "bing", "brave", "google"];

fn address(engine: &str, q: &str, fresh: &str) -> String {
    let q = encode(q);
    let day = &fresh.get(..1).unwrap_or("");
    let with = |s: String| if day.is_empty() { String::new() } else { s };
    match engine {
        "duckduckgo" => format!("https://html.duckduckgo.com/html/?q={q}{}", with(format!("&df={day}"))),
        "bing" => format!("https://www.bing.com/search?q={q}&setlang=en{}", with(format!("&filters=ex1%3a%22ez{}%22", match *day { "d" => "1", "w" => "2", "m" => "3", _ => "5" }))),
        "brave" => format!("https://search.brave.com/search?q={q}{}", with(format!("&tf=p{day}"))),
        _ => format!("https://www.google.com/search?q={q}&num=10&hl=en{}", with(format!("&tbs=qdr:{day}"))),
    }
}

fn parse(engine: &str, html: &str) -> Vec<Hit> {
    let mut out = Vec::new();
    match engine {
        "duckduckgo" => {
            for block in html.split("result__a").skip(1) {
                let tag = block.split('>').next().unwrap_or("");
                let Some(url) = attribute(tag, "href") else { continue };
                let url = field(&url, "uddg").unwrap_or(url);
                let title = block.split_once('>').map_or("", |b| b.1.split("</a>").next().unwrap_or(""));
                let text = block.split_once("result__snippet").and_then(|b| b.1.split_once('>')).map_or("", |b| b.1.split("</a>").next().unwrap_or(""));
                out.push(Hit { title: plain(title), url, text: plain(text) });
            }
        }
        "bing" => {
            for block in html.split("<li class=\"b_algo\"").skip(1) {
                // (computers get the link in the heading, phones the heading in the link)
                let heading = between(block, "<h2", "</h2>").and_then(|h| links(h).into_iter().next());
                let Some((url, _, title)) = heading.or_else(|| links(block).into_iter().find(|l| l.2.contains("<h2"))) else { continue };
                // (Bing wraps addresses: u=a1 and the real one in base64)
                let real = field(&url, "u").and_then(|u| {
                    use base64::Engine;
                    let b = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(u.strip_prefix("a1")?.trim_end_matches('=')).ok()?;
                    String::from_utf8(b).ok()
                });
                out.push(Hit { title: plain(&title), url: real.unwrap_or(url), text: between(block, "<p", "</p>").map(plain).unwrap_or_default() });
            }
        }
        "brave" => {
            for block in html.split("class=\"snippet ").skip(1).filter(|b| b.split('>').next().unwrap_or("").contains("data-type=\"web\"")) {
                // (its links may go through its own /go/ address)
                let Some((url, _, inside)) = links(block).into_iter().find(|l| l.0.starts_with("http") || l.0.starts_with("/go/")) else { continue };
                let url = if url.starts_with('/') { format!("{BRAVE}{url}") } else { url };
                let mut title = between(&inside, "class=\"title", "</div>").map(plain).filter(|t| !t.is_empty()).unwrap_or_else(|| plain(&inside));
                let site = between(&inside, "<cite", "</cite>").map(plain).unwrap_or_default();
                let site = site.trim_start_matches("https://").split_whitespace().next().unwrap_or("").to_string();
                if url.starts_with(BRAVE) && !site.is_empty() {
                    title += &format!(" ({site})");
                }
                let text = ["class=\"content", "class=\"description"].iter().find_map(|c| between(block, c, "</div>").map(plain).filter(|t| !t.is_empty())).unwrap_or_default();
                out.push(Hit { title, url, text });
            }
        }
        _ => {
            for (url, _, inside) in links(html) {
                let url = if url.starts_with("/url?") { field(&url, "q").unwrap_or_default() } else { url };
                if let Some(t) = between(&inside, "<h3", "</h3>") {
                    out.push(Hit { title: plain(t), url, text: String::new() });
                }
            }
        }
    }
    out.retain(|h| h.url.starts_with("http") && !h.title.is_empty() && !h.url.contains("duckduckgo.com/y.js") && !h.url.contains("bing.com/aclick"));
    out
}

/// One address for the same page.
fn canonical(url: &str) -> String {
    let u = url.split('#').next().unwrap_or(url);
    let (page, q) = u.split_once('?').unwrap_or((u, ""));
    let q: Vec<&str> = q.split('&').filter(|p| !p.is_empty() && !p.starts_with("utm_")).collect();
    let page = page.trim_end_matches('/').replacen("http://", "https://", 1).replacen("://www.", "://", 1).to_lowercase();
    if q.is_empty() { page } else { format!("{page}?{}", q.join("&")) }
}

fn host(url: &str) -> &str {
    url.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("")
}

/// Whether a result is about the question: it has half of its words. (Some
/// engines give callers they take for machines a page about something else.)
fn fits(q: &str, h: &Hit) -> bool {
    const COMMON: &[&str] = &["how", "what", "who", "why", "when", "where", "which", "the", "and", "for", "are", "was", "does", "did", "with", "from", "that", "this", "best", "top", "site"];
    let q = q.to_lowercase();
    // (a word's start is enough: "stage" is in "staging" too)
    let mut words: Vec<&str> = q.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.len() > 2 && !COMMON.contains(w)).map(|w| &w[..w.len().min(4)]).collect();
    words.sort();
    words.dedup();
    let all = format!("{} {} {}", h.title, h.text, h.url.split(BRAVE).next().unwrap_or("")).to_lowercase();
    !q.is_ascii() || words.iter().filter(|w| all.contains(**w)).count() >= words.len().div_ceil(2).min(3)
}

/// Whether most of an engine's answer is.
fn related(q: &str, hits: &[Hit]) -> bool {
    hits.iter().filter(|h| fits(q, h)).count() * 2 >= hits.len()
}

/// Their lists into one: what stands high in any of them first, three from
/// one site at most.
fn merge(lists: Vec<Vec<Hit>>, count: usize) -> Vec<Hit> {
    let (mut seen, mut hosts, mut out) = (HashSet::new(), Vec::<String>::new(), Vec::new());
    let deep = lists.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..deep {
        for h in lists.iter().filter_map(|l| l.get(i)) {
            let site = host(&h.url).to_string();
            if (hosts.iter().filter(|s| **s == site).count() < 3 || h.url.starts_with(BRAVE)) && seen.insert(canonical(&h.url)) {
                hosts.push(site);
                out.push(h.clone());
            }
        }
    }
    out.truncate(count);
    out
}

/// Refuses what isn't a public web page.
fn public(url: &str) -> Result<(), String> {
    let site = host(url);
    if !(url.starts_with("https://") || url.starts_with("http://")) || site.is_empty() {
        return Err(format!("'{url}' is not a web address; it starts with https://"));
    }
    if site.contains('@') || url.contains("nvapi-") {
        return Err("an address may not carry a password or a key".into());
    }
    let (name, port) = match site.rsplit_once(':') {
        Some((n, p)) if p.parse::<u16>().is_ok() => (n, p.parse().unwrap()),
        _ => (site, 443),
    };
    let inner = |ip: IpAddr| match ip {
        IpAddr::V4(i) => i.is_private() || i.is_loopback() || i.is_link_local() || i.is_unspecified() || i.is_broadcast() || i.is_multicast() || i.octets()[0] == 0 || i.octets()[0] == 100 && i.octets()[1] & 0xc0 == 64,
        IpAddr::V6(i) => i.is_loopback() || i.is_unspecified() || i.is_multicast() || i.segments()[0] & 0xfe00 == 0xfc00 || i.segments()[0] & 0xffc0 == 0xfe80 || i.to_ipv4_mapped().is_some_and(|v| v.is_private() || v.is_loopback() || v.is_link_local()),
    };
    let found = (name.trim_matches(['[', ']']), port).to_socket_addrs().map_err(|_| format!("there is no site called {name}, or no connection"))?;
    if found.map(|a| a.ip()).any(inner) {
        return Err("that address is inside a private network; only public pages can be read".into());
    }
    Ok(())
}

impl Browser {
    pub fn new(http: Arc<dyn Http>, search: Search) -> Browser {
        Browser { http, search, memory: Mutex::default(), guard: public }
    }

    fn page(&self, url: &str) -> Result<(String, String), String> {
        if let Some(p) = self.memory.lock().unwrap_or_else(|e| e.into_inner()).pages.iter().find(|p| p.1 == url && p.0.elapsed() < Duration::from_secs(900)) {
            return Ok(p.2.clone());
        }
        let mut at = url.to_string();
        for _ in 0..6 {
            (self.guard)(&at)?;
            let r = self.http.send(Request { url: &at, headers: &[("User-Agent", AGENT), ("Accept", "text/html,application/xhtml+xml,text/plain,application/json;q=0.9,*/*;q=0.5"), ("Accept-Language", "en;q=0.9,*;q=0.5")], seconds: 25, most: PAGE, body: None })?;
            if (300..400).contains(&r.status) {
                let to = r.header("location").ok_or("the page moved without saying where")?;
                at = if to.starts_with("http") {
                    to.into()
                } else if let Some(rest) = to.strip_prefix("//") {
                    format!("https://{rest}")
                } else {
                    let root = at.find("://").map_or(0, |i| i + 3);
                    let end = if to.starts_with('/') { at[root..].find('/').map_or(at.len(), |i| root + i) } else { at.rfind('/').filter(|i| *i >= root).map_or(at.len(), |i| i + 1) };
                    format!("{}{to}", &at[..end])
                };
                continue;
            }
            if r.status != 200 {
                return Err(format!("{} answered HTTP {}{}", host(&at), r.status, if [401, 403, 429].contains(&r.status) { ": it doesn't let apps read it; try another page" } else { "" }));
            }
            let kind = r.header("content-type").unwrap_or("text/html").to_lowercase();
            if !["text", "json", "xml", "javascript"].iter().any(|k| kind.contains(k)) {
                return Err(format!("that is a {kind} file, not a page with text"));
            }
            let body = String::from_utf8_lossy(&r.body);
            let p = if kind.contains("html") { readable(&body) } else { (String::new(), body.into_owned()) };
            // Brave's own page between a result and its site: it names the site.
            let next = || p.1.split_once("is sending you to ")?.1.split_whitespace().find(|w| w.starts_with("https://") || w.starts_with("http://"));
            if let Some(to) = at.starts_with(BRAVE).then(next).flatten() {
                at = to.into();
                continue;
            }
            let mut m = self.memory.lock().unwrap_or_else(|e| e.into_inner());
            m.pages.retain(|p| p.0.elapsed() < Duration::from_secs(900));
            if m.pages.len() > 20 {
                m.pages.remove(0);
            }
            m.pages.push((Instant::now(), url.into(), p.clone()));
            return Ok(p);
        }
        Err("the page sends its visitors in circles".into())
    }

    /// A page's text from `offset`, or around where it says `find`.
    pub fn fetch(&self, url: &str, offset: usize, most: usize, what: &str) -> Result<Value, String> {
        let url = url.trim();
        let (title, text) = self.page(url)?;
        let all: Vec<char> = text.chars().collect();
        let most = most.clamp(500, 20_000);
        let mut from = offset.min(all.len());
        if !what.trim().is_empty() {
            let low: Vec<char> = all.iter().map(|c| c.to_ascii_lowercase()).collect();
            let w: Vec<char> = what.trim().chars().map(|c| c.to_ascii_lowercase()).collect();
            match (from..=low.len().saturating_sub(w.len())).find(|&i| low[i..].starts_with(&w)) {
                Some(i) => from = i.saturating_sub(300),
                None => return Err(format!("the page doesn't say '{}' after character {from} of {}", what.trim(), all.len())),
            }
        }
        let to = (from + most).min(all.len());
        let mut v = json!({ "url": url, "title": title, "text": all[from..to].iter().collect::<String>(), "characters": all.len() });
        if all.is_empty() {
            v["note"] = "The page has no text of its own; it may need a browser that runs scripts.".into();
        }
        if to < all.len() {
            v["next_offset"] = to.into();
        }
        Ok(v)
    }

    fn api(&self, q: &str, count: usize, fresh: &str) -> Result<Vec<Hit>, String> {
        let key = self.search.key.trim();
        let bearer = format!("Bearer {key}");
        let days = match fresh { "day" => 1, "week" => 7, "month" => 31, _ => 365 };
        let mut body = None;
        let mut url = String::new();
        let auth = match self.search.service.as_str() {
            "brave" => {
                url = format!("https://api.search.brave.com/res/v1/web/search?q={}&count={count}{}", encode(q), if fresh.is_empty() { String::new() } else { format!("&freshness=p{}", &fresh[..1]) });
                ("X-Subscription-Token", key)
            }
            "tavily" => {
                url += "https://api.tavily.com/search";
                let mut b = json!({ "query": q, "max_results": count });
                if !fresh.is_empty() {
                    b["time_range"] = fresh.into();
                }
                body = Some(b);
                ("Authorization", bearer.as_str())
            }
            "serper" => {
                url += "https://google.serper.dev/search";
                let mut b = json!({ "q": q, "num": count });
                if !fresh.is_empty() {
                    b["tbs"] = format!("qdr:{}", &fresh[..1]).into();
                }
                body = Some(b);
                ("X-API-KEY", key)
            }
            _ => {
                url += "https://api.exa.ai/search";
                let mut b = json!({ "query": q, "numResults": count, "contents": { "highlights": true } });
                if !fresh.is_empty() {
                    let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400) as i64 - days;
                    b["startPublishedDate"] = date(day).into();
                }
                body = Some(b);
                ("x-api-key", key)
            }
        };
        let body = body.map(|b| b.to_string().into_bytes());
        let r = self.http.send(Request { url: &url, headers: &[auth, ("Accept", "application/json"), ("Content-Type", "application/json")], body: body.as_deref(), seconds: 25, most: PAGE })?;
        if r.status != 200 {
            return Err(format!("the search service answered HTTP {}", r.status));
        }
        let v = r.json()?;
        let list = [&v["web"]["results"], &v["results"], &v["organic"]].into_iter().find_map(|l| l.as_array()).cloned().unwrap_or_default();
        let text = |h: &Value, keys: &[&str]| keys.iter().find_map(|k| h[*k].as_str().map(String::from).or_else(|| h[*k][0].as_str().map(String::from))).unwrap_or_default();
        Ok(list.iter().map(|h| Hit { title: text(h, &["title"]), url: text(h, &["url", "link"]), text: plain(&text(h, &["description", "content", "snippet", "highlights", "text"])) }).filter(|h| h.url.starts_with("http")).collect())
    }

    /// The free engines, all at once; those that answer in time count.
    fn free(&self, q: &str, fresh: &str) -> Result<Vec<Vec<Hit>>, String> {
        let (tx, rx) = mpsc::channel();
        for (i, engine) in ENGINES.iter().enumerate() {
            let (tx, http, url) = (tx.clone(), self.http.clone(), address(engine, q, fresh));
            std::thread::spawn(move || {
                let r = http.send(Request { url: &url, headers: &[("User-Agent", AGENT), ("Accept", "text/html"), ("Accept-Language", "en-US,en;q=0.9")], seconds: 25, most: PAGE, body: None });
                let hits = match r {
                    Ok(r) if r.status == 200 => Ok(parse(engine, &String::from_utf8_lossy(&r.body))),
                    Ok(r) => Err(format!("{engine}: HTTP {}", r.status)),
                    Err(e) => Err(format!("{engine}: {e}")),
                };
                let _ = tx.send((i, hits));
            });
        }
        drop(tx);
        let (mut got, mut why) = (vec![Vec::new(); ENGINES.len()], Vec::new());
        let mut until = Instant::now() + Duration::from_secs(28);
        while let Ok((i, hits)) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            match hits {
                Ok(h) if !h.is_empty() && !related(q, &h) => why.push(format!("{}: nothing to do with it", ENGINES[i])),
                Ok(h) if !h.is_empty() => {
                    got[i] = h;
                    // The others get a moment more.
                    until = until.min(Instant::now() + Duration::from_millis(1200));
                }
                Ok(_) => why.push(format!("{}: nothing", ENGINES[i])),
                Err(e) => why.push(e),
            }
        }
        if got.iter().all(Vec::is_empty) { Err(why.join("; ")) } else { Ok(got) }
    }

    pub fn search(&self, q: &str, count: usize, fresh: &str, read: usize) -> Result<Value, String> {
        let (q, count) = (q.trim(), count.clamp(1, 20));
        if q.is_empty() || q.len() > 400 {
            return Err("a search has 1 to 400 characters".into());
        }
        let known = format!("{q}\n{fresh}\n{count}");
        let old = self.memory.lock().unwrap_or_else(|e| e.into_inner()).searches.iter().find(|s| s.1 == known && s.0.elapsed() < Duration::from_secs(600)).map(|s| s.2.clone());
        let hits = match old {
            Some(h) => h,
            None => {
                let paid = !self.search.service.is_empty() && !self.search.key.trim().is_empty();
                let bought = if paid { self.api(q, count, fresh).unwrap_or_default() } else { Vec::new() };
                let lists = match bought {
                    b if !b.is_empty() => vec![b],
                    // (a used-up key doesn't end the search)
                    _ => self.free(q, fresh).map_err(|e| format!("no search engine answered ({e}); try other words, or web_fetch a page you know"))?,
                };
                let mut h = merge(lists, 60);
                h.sort_by_key(|h| !fits(q, h));
                h.truncate(count);
                let mut m = self.memory.lock().unwrap_or_else(|e| e.into_inner());
                m.searches.retain(|s| s.0.elapsed() < Duration::from_secs(600));
                m.searches.push((Instant::now(), known, h.clone()));
                h
            }
        };
        let read = read.min(4);
        let texts: Vec<Option<String>> = std::thread::scope(|s| {
            let jobs: Vec<_> = hits.iter().take(read).map(|h| s.spawn(move || self.page(&h.url).ok().map(|p| p.1.chars().take(3000).collect::<String>()))).collect();
            jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
        });
        Ok(json!({ "results": hits.iter().enumerate().map(|(i, h)| {
            let mut v = json!({ "title": h.title, "url": h.url, "about": h.text });
            if let Some(Some(t)) = texts.get(i) {
                v["text"] = t.as_str().into();
            }
            v
        }).collect::<Vec<_>>() }))
    }
}

/// Days since 1970 as `YYYY-MM-DD`.
pub(crate) fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + (m <= 2) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Response;

    struct Net;
    impl Http for Net {
        fn get(&self, _: &str) -> Result<Response, String> {
            Err("offline".into())
        }
        fn post(&self, _: &str, _: &[(&str, &str)], _: &Value) -> Result<Response, String> {
            Err("offline".into())
        }
        fn send(&self, r: Request) -> Result<Response, String> {
            let html = |s: &str| Ok(Response { status: 200, body: s.as_bytes().to_vec(), headers: vec![("content-type".into(), "text/html".into())] });
            match host(r.url) {
                "html.duckduckgo.com" => html(r#"<div><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fa.org%2Fx%3Fb%3D1&amp;rut=2">A &amp; <b>B</b></a><a class="result__snippet" href="z">About <b>it</b></a></div>"#),
                "www.bing.com" => html(r#"<li class="b_algo" data-id><h2 class=""><a target="_blank" href="https://www.bing.com/ck/a?!&amp;&amp;p=1&amp;u=a1aHR0cHM6Ly9iLm9yZy8&amp;ntb=1">Bee</a></h2><div><p class="x">Buzz</p></div></li><li class="b_algo"><h2><a href="https://www.a.org/x/?b=1&amp;utm_source=q">Same</a></h2></li>"#),
                "search.brave.com" if r.url.contains("/search?") => Err("timed out".into()),
                "www.google.com" => Ok(Response { status: 429, ..Default::default() }),
                "a.org" => Ok(Response { status: 302, headers: vec![("location".into(), "/moved".into())], ..Default::default() }),
                "search.brave.com" => html("<p>The link you followed is sending you to c.org: https://c.org/</p>"),
                _ => html("<html><head><title>T &#39;1&#39;</title><style>p{}</style></head><body><h1>Head</h1><script>if (a<b) {}</script><link media=\"(width >= 40rem)\" rel=x><p title='>'>One<br>two&nbsp;&lt;3</p><ul><li>x</li></ul></body></html>"),
            }
        }
    }

    #[test]
    fn engines_are_brought_together() {
        let b = Browser { guard: |_| Ok(()), ..Browser::new(Arc::new(Net), Search { service: "tavily".into(), key: "k".into() }) };
        let r = b.search("a b", 8, "week", 0).unwrap();
        let r = r["results"].as_array().unwrap();
        assert_eq!(r[0], json!({ "title": "A & B", "url": "https://a.org/x?b=1", "about": "About it" }));
        assert_eq!((r[1]["url"].as_str(), r[1]["about"].as_str(), r.len()), (Some("https://b.org/"), Some("Buzz"), 2));
    }

    #[test]
    fn a_phone_page_and_a_decoy() {
        let h = parse("bing", r#"<li class="b_algo" data-id iid=1><link rel="stylesheet" href="/x.css"/><div><a class="tilk" href="https://tire.ca/x"><div>tire.ca</div></a></div><div class="b_algoheader"><a href="https://tire.ca/x" h="ID"><h2>Tires</h2></a></div><div><p class="b_lineclamp3">Bikes</p></div></li>"#);
        assert_eq!((h.len(), h[0].title.as_str(), h[0].url.as_str(), h[0].text.as_str()), (1, "Tires", "https://tire.ca/x", "Bikes"));
        assert!(!related("how to stage a school play", &h) && !related("mountain bikes in Laval", &h) && related("bike shops", &h) && related("\u{5b66}\u{6821}", &h) && related("how to", &h));
    }

    #[test]
    fn brave_s_page() {
        let h = parse("brave", r#"<div class="snippet x" id="llm-snippet"><a href="https://no.org/">No</a></div><div class="snippet x" data-pos="0" data-type="web"><div><a href="/go/v1/Ae3" class="l1"><div><div>Drama</div><cite class="u"><!--[0-->https://<!--]-->drama.com <span>› blog</span></cite></div><div class="title line" title="Nine">Nine Tips</div></a><div class="generic-snippet"><div class="content d"><span>May -</span> <span>Take <strong>time</strong></span></div></div></div></div><a href="https://hackerone.com/brave">Report</a>"#);
        assert_eq!(h, [Hit { title: "Nine Tips (drama.com)".into(), url: "https://search.brave.com/go/v1/Ae3".into(), text: "May - Take time".into() }]);
    }

    #[test]
    fn pages_become_text() {
        let b = Browser { guard: |_| Ok(()), ..Browser::new(Arc::new(Net), Search::default()) };
        let p = b.fetch("https://c.org/", 0, 5000, "").unwrap();
        assert_eq!((p["title"].as_str(), p["text"].as_str()), (Some("T '1'"), Some("## Head\nOne\ntwo <3\n- x")));
        assert!(b.fetch("https://c.org/", 0, 5000, "TWO").unwrap()["text"].as_str().unwrap().contains("two"));
        assert!(b.fetch("https://search.brave.com/go/v1/x", 0, 5000, "").unwrap()["text"].as_str().unwrap().starts_with("## Head"));
        assert!(b.fetch("https://c.org/", 0, 5000, "zebra").is_err());
        assert!(b.fetch("https://a.org/x", 0, 5000, "").unwrap_err().contains("circles"));
    }

    #[test]
    fn private_places_are_refused() {
        for u in ["http://127.0.0.1/", "http://192.168.1.1/admin", "https://[::1]/", "http://169.254.169.254/x", "file:///etc/passwd", "https://me:pw@8.8.8.8/", "https://8.8.8.8/?k=nvapi-1"] {
            assert!(public(u).is_err(), "{u}");
        }
        assert!(public("https://8.8.8.8/").is_ok());
        assert_eq!((date(0), date(20_809)), ("1970-01-01".into(), "2026-12-22".into()));
    }
}
