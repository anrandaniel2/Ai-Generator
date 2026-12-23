//! The outside world, behind two traits so tests need no network.

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    pub fn json(&self) -> Result<Value, String> {
        serde_json::from_slice(&self.body).map_err(|e| format!("HTTP {}: not JSON ({e})", self.status))
    }
}

pub trait Http: Send + Sync {
    fn get(&self, url: &str) -> Result<Response, String>;
    fn post(&self, url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Response, String>;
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
            .user_agent("RobloxCreator/0.2")
            .build()
            .into())
    }
}

const MAX_BODY: u64 = 64 << 20;

fn read(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Response, String> {
    let mut r = r.map_err(|e| e.to_string())?;
    let status = r.status().as_u16();
    let body = r.body_mut().with_config().limit(MAX_BODY).read_to_vec().map_err(|e| e.to_string())?;
    Ok(Response { status, body })
}

impl Http for Web {
    fn get(&self, url: &str) -> Result<Response, String> {
        read(self.0.get(url).call())
    }
    fn post(&self, url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Response, String> {
        let mut req = self.0.post(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        read(req.send_json(body))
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
