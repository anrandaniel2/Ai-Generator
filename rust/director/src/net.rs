//! The outside world, behind two traits so tests need no network.

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

#[derive(Default)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
    /// Names in lower case.
    pub headers: Vec<(String, String)>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|h| h.0 == name).map(|h| h.1.as_str())
    }
    pub fn json(&self) -> Result<Value, String> {
        serde_json::from_slice(&self.body).map_err(|e| format!("HTTP {}: not JSON ({e})", self.status))
    }
}

/// A request with everything about it spelt out. Redirects are not followed.
#[derive(Clone, Copy, Default)]
pub struct Request<'a> {
    pub url: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    /// A POST when there is one, with its own `Content-Type` among the headers.
    pub body: Option<&'a [u8]>,
    /// 0 for the client's own patience.
    pub seconds: u64,
    /// Bytes to read; what comes after is dropped. 0 for the client's limit.
    pub most: u64,
}

pub trait Http: Send + Sync {
    fn get(&self, url: &str) -> Result<Response, String>;
    fn post(&self, url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Response, String>;
    fn send(&self, r: Request) -> Result<Response, String> {
        let _ = r;
        Err("offline".into())
    }
}

/// Text as part of an address.
pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Asset files. The engine host implements this with Rustudio's own loader,
/// so a signed-in user's permissions apply and refusals stay refusals.
pub trait Assets: Send + Sync {
    fn fetch(&self, id: u64) -> Result<Arc<Vec<u8>>, String>;
}

pub struct Web(ureq::Agent);

impl Default for Web {
    fn default() -> Self {
        Web(ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(300)))
            .timeout_connect(Some(Duration::from_secs(15)))
            .http_status_as_error(false)
            .user_agent("RobloxCreator/0.4")
            .build()
            .into())
    }
}

const MAX_BODY: u64 = 64 << 20;

fn read(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>, most: u64) -> Result<Response, String> {
    let mut r = r.map_err(|e| e.to_string())?;
    let status = r.status().as_u16();
    let headers = headers(&r);
    let body = r.body_mut().with_config().limit(most).read_to_vec().map_err(|e| e.to_string())?;
    Ok(Response { status, body, headers })
}

/// Reads no more than `most` bytes and drops the rest.
fn cut(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>, most: u64) -> Result<Response, String> {
    use std::io::Read;
    let mut r = r.map_err(|e| e.to_string())?;
    let status = r.status().as_u16();
    let headers = headers(&r);
    let mut body = Vec::new();
    r.body_mut().as_reader().take(most).read_to_end(&mut body).map_err(|e| e.to_string())?;
    Ok(Response { status, body, headers })
}

fn headers(r: &ureq::http::Response<ureq::Body>) -> Vec<(String, String)> {
    r.headers().iter().filter_map(|(k, v)| Some((k.as_str().to_ascii_lowercase(), v.to_str().ok()?.to_string()))).collect()
}

impl Http for Web {
    fn get(&self, url: &str) -> Result<Response, String> {
        read(self.0.get(url).call(), MAX_BODY)
    }
    fn post(&self, url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Response, String> {
        let mut req = self.0.post(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        read(req.send_json(body), MAX_BODY)
    }
    fn send(&self, r: Request) -> Result<Response, String> {
        let limit = Some(Duration::from_secs(if r.seconds == 0 { 120 } else { r.seconds }));
        let most = if r.most == 0 { MAX_BODY } else { r.most };
        match r.body {
            Some(body) => {
                let mut q = self.0.post(r.url).config().timeout_global(limit).max_redirects(0).max_redirects_will_error(false).build();
                for (k, v) in r.headers {
                    q = q.header(*k, *v);
                }
                cut(q.send(body), most)
            }
            None => {
                let mut q = self.0.get(r.url).config().timeout_global(limit).max_redirects(0).max_redirects_will_error(false).build();
                for (k, v) in r.headers {
                    q = q.header(*k, *v);
                }
                cut(q.call(), most)
            }
        }
    }
}

/// Anonymous asset delivery, for tools that run without the engine.
impl Assets for Web {
    fn fetch(&self, id: u64) -> Result<Arc<Vec<u8>>, String> {
        let r = self.get(&format!("https://assetdelivery.roblox.com/v1/asset?id={id}"))?;
        match r.status {
            200 => Ok(Arc::new(r.body)),
            401 | 403 => Err(format!("Roblox only gives asset {id} to accounts allowed to use it (HTTP {})", r.status)),
            s => Err(format!("asset {id}: HTTP {s}")),
        }
    }
}
