use reel_director::net::{Http, Request, Web};
const AGENT: &str = "Mozilla/5.0 (Linux; Android 15; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";
fn main() {
    let q = "how+to+stage+a+school+play";
    for (name, url) in [
        ("brave", format!("https://search.brave.com/search?q={q}")),
        ("ddg", format!("https://html.duckduckgo.com/html/?q={q}")),
        ("google", format!("https://www.google.com/search?q={q}&num=10&hl=en")),
        ("bing", format!("https://www.bing.com/search?q={q}&setlang=en")),
        ("mojeek", format!("https://www.mojeek.com/search?q={q}")),
    ] {
        match Web::default().send(Request { url: &url, headers: &[("User-Agent", AGENT), ("Accept", "text/html"), ("Accept-Language", "en-US,en;q=0.9")], seconds: 25, most: 4 << 20, body: None }) {
            Ok(r) => {
                println!("{name} {} {}", r.status, r.body.len());
                std::fs::write(format!("{name}.html"), r.body).unwrap();
            }
            Err(e) => println!("{name} {e}"),
        }
    }
}
