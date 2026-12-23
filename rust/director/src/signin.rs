//! Signing in with Roblox's Quick Log In, from any point: what is needed to
//! go on is in `Pending`, which can be kept in a file. Confirming happens in
//! the Roblox app, and Android may stop this app while that is open; it then
//! carries on where it was. The calls are those of Rustudio's
//! `quick_login.rs`, which has to stay alive from the code to the session.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::net::{Http, Request, Response};

const CREATE: &str = "https://apis.roblox.com/auth-token-service/v1/login/create";
const STATUS: &str = "https://apis.roblox.com/auth-token-service/v1/login/status";
const LOGIN: &str = "https://auth.roblox.com/v2/login";

/// A code that waits to be confirmed. The key proves that this app asked for
/// it and is sent to nobody but Roblox.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    pub code: String,
    key: String,
}

#[derive(Debug, PartialEq)]
pub enum Step {
    /// Nobody has entered the code.
    Waiting,
    /// This account is being asked to confirm.
    Linked(String),
    /// Confirmed: a session of this app's own.
    Session(String),
    /// Over; why.
    Ended(String),
}

/// POSTs, once more with the token that a refusal hands back.
fn post(http: &dyn Http, url: &str, body: &Value) -> Result<Response, String> {
    let body = body.to_string();
    let send = |token: &str| {
        let headers = [("Content-Type", "application/json"), ("Accept", "application/json"), ("x-csrf-token", token)];
        // (a connection from before the app slept is dead: don't wait for it)
        http.send(Request { url, headers: &headers[..if token.is_empty() { 2 } else { 3 }], body: Some(body.as_bytes()), seconds: 15, most: 1 << 20 })
    };
    let r = send("")?;
    match r.header("x-csrf-token") {
        Some(t) if r.status == 403 && r.header("rblx-challenge-id").is_none() => send(&t.to_string()),
        _ => Ok(r),
    }
}

fn why(r: &Response) -> String {
    let said = r.json().ok().and_then(|v| v["errors"][0]["message"].as_str().map(str::to_string));
    format!("HTTP {}{}", r.status, said.map(|s| format!(": {s}")).unwrap_or_default())
}

pub fn begin(http: &dyn Http) -> Result<Pending, String> {
    let r = post(http, CREATE, &json!({})).map_err(|e| format!("Roblox can't be reached ({e})"))?;
    let v = if r.status == 200 { r.json()? } else { return Err(format!("Roblox gave no sign-in code ({})", why(&r))) };
    match (v["code"].as_str(), v["privateKey"].as_str()) {
        (Some(code), Some(key)) if !code.is_empty() => Ok(Pending { code: code.into(), key: key.into() }),
        _ => Err("Roblox gave no sign-in code".into()),
    }
}

/// Where a code is now. An error is a hiccup: ask again.
pub fn look(http: &dyn Http, p: &Pending) -> Result<Step, String> {
    let r = post(http, STATUS, &json!({ "code": p.code, "privateKey": p.key }))?;
    if r.status == 400 || r.status == 404 {
        return Ok(Step::Ended("The code ran out before it was confirmed. Start again.".into()));
    }
    if r.status != 200 {
        return Err(why(&r));
    }
    let v = r.json()?;
    match v["status"].as_str().unwrap_or("") {
        "Created" => Ok(Step::Waiting),
        "UserLinked" => Ok(Step::Linked(v["accountName"].as_str().unwrap_or("").into())),
        "Validated" => finish(http, p),
        "Cancelled" => Ok(Step::Ended("The sign-in was turned down in Roblox.".into())),
        _ => Ok(Step::Ended("The code ran out before it was confirmed. Start again.".into())),
    }
}

fn finish(http: &dyn Http, p: &Pending) -> Result<Step, String> {
    let r = post(http, LOGIN, &json!({ "ctype": "AuthToken", "cvalue": p.code, "password": p.key }))?;
    let session = r.headers.iter().filter(|h| h.0 == "set-cookie").find_map(|h| {
        let (name, rest) = h.1.split_once('=')?;
        let value = rest.split(';').next()?.trim();
        (name.trim() == ".ROBLOSECURITY" && !value.is_empty()).then(|| value.to_string())
    });
    match session {
        Some(s) => Ok(Step::Session(s)),
        None if r.header("rblx-challenge-id").is_some() => Ok(Step::Ended("Roblox wants to verify this sign-in another way, which it only does in its own app. Try again later.".into())),
        None if r.status == 429 || r.status >= 500 => Err(why(&r)),
        None => Ok(Step::Ended(format!("Roblox didn't sign in ({})", why(&r)))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Roblox, with the code confirmed after a dropped connection.
    struct Roblox(Mutex<Vec<String>>);
    impl Http for Roblox {
        fn get(&self, _: &str) -> Result<Response, String> {
            unreachable!()
        }
        fn post(&self, _: &str, _: &[(&str, &str)], _: &Value) -> Result<Response, String> {
            unreachable!()
        }
        fn send(&self, r: Request) -> Result<Response, String> {
            let answer = |status, v: Value, headers: &[(&str, &str)]| Ok(Response { status, body: v.to_string().into_bytes(), headers: headers.iter().map(|h| (h.0.to_string(), h.1.to_string())).collect() });
            if !r.headers.iter().any(|h| *h == ("x-csrf-token", "t")) {
                return answer(403, json!({}), &[("x-csrf-token", "t")]);
            }
            let mut seen = self.0.lock().unwrap();
            seen.push(r.url.rsplit('/').next().unwrap().into());
            let body: Value = serde_json::from_slice(r.body.unwrap()).unwrap();
            match (r.url, seen.len()) {
                (CREATE, _) => answer(200, json!({ "code": "ABC123", "privateKey": "k" }), &[]),
                (STATUS, 2) => answer(200, json!({ "status": "Created" }), &[]),
                (STATUS, 3) => Err("connection reset".into()),
                (STATUS, 4) => answer(200, json!({ "status": "UserLinked", "accountName": "Builder" }), &[]),
                (STATUS, _) => answer(200, json!({ "status": "Validated" }), &[]),
                (LOGIN, 6) => Err("no address".into()),
                _ => {
                    assert_eq!((&body["cvalue"], &body["password"]), (&json!("ABC123"), &json!("k")));
                    answer(200, json!({}), &[("set-cookie", "x=1; path=/"), ("set-cookie", ".ROBLOSECURITY=_|secret; domain=.roblox.com")])
                }
            }
        }
    }

    #[test]
    fn a_confirmed_code_survives_trouble() {
        let r = Roblox(Mutex::default());
        let p = begin(&r).unwrap();
        assert_eq!(p.code, "ABC123");
        // kept in a file and read again by a new process
        let p: Pending = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(look(&r, &p), Ok(Step::Waiting));
        assert!(look(&r, &p).is_err());
        assert_eq!(look(&r, &p), Ok(Step::Linked("Builder".into())));
        assert!(look(&r, &p).is_err(), "the last call failed: not over yet");
        assert_eq!(look(&r, &p), Ok(Step::Session("_|secret".into())));
    }

    /// Roblox itself still answers as this expects: a code, that then waits,
    /// also when asked by an app that has started anew.
    #[test]
    #[ignore = "asks Roblox"]
    fn roblox_gives_a_code() {
        let p = begin(&crate::net::Web::default()).unwrap();
        assert!(p.code.len() >= 4 && !p.key.is_empty());
        let kept: Pending = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(look(&crate::net::Web::default(), &kept).unwrap(), Step::Waiting);
        // nobody has confirmed it, so there is no session to be had
        assert!(!matches!(finish(&crate::net::Web::default(), &kept), Ok(Step::Session(_))));
        assert!(matches!(look(&crate::net::Web::default(), &Pending { code: "NOSUCH".into(), key: "x".into() }), Ok(Step::Ended(_))));
    }
}
