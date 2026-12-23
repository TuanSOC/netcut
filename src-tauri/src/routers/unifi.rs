//! UniFi Network controller, using the same endpoints as its own web interface.
//! Ubiquiti does not document these, so a controller update may break them.

use std::collections::HashSet;

use async_trait::async_trait;
use reqwest::{Client, Response, StatusCode};
use serde_json::{json, Value};
use tokio::sync::Mutex;

use super::{
    http::{check, net, pinned_client},
    Connection, Router,
};
use crate::utils::{
    error::{AppError, AppResult},
    mac::MacAddr,
};

pub struct Unifi {
    http: Client,
    conn: Connection,
    session: Mutex<Option<Session>>,
}

#[derive(Clone)]
struct Session {
    /// `/proxy/network` on UniFi OS consoles, empty on a standalone controller.
    prefix: &'static str,
    csrf: Option<String>,
}

fn csrf(r: &Response) -> Option<String> {
    r.headers().get("x-csrf-token").and_then(|v| v.to_str().ok()).map(String::from)
}

impl Unifi {
    pub fn new(conn: Connection) -> AppResult<Self> {
        if conn.site.is_empty() || !conn.site.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(AppError::InvalidInput("site".into()));
        }
        Ok(Self { http: pinned_client(&conn)?, conn, session: Mutex::default() })
    }

    async fn session(&self) -> AppResult<Session> {
        let mut slot = self.session.lock().await;
        if let Some(s) = &*slot {
            return Ok(s.clone());
        }
        let body = json!({ "username": self.conn.username, "password": self.conn.password });
        for (path, prefix) in [("/api/auth/login", "/proxy/network"), ("/api/login", "")] {
            let r = self.http.post(format!("{}{path}", self.conn.base_url)).json(&body).send().await.map_err(net)?;
            match r.status() {
                StatusCode::NOT_FOUND => continue,
                // A standalone controller answers a wrong password with 400.
                StatusCode::BAD_REQUEST => return Err(AppError::RouterAuth),
                s if s.as_u16() == 499 => {
                    return Err(AppError::Router(
                        "the account uses two-factor sign-in; create a local administrator for this app".into(),
                    ))
                }
                _ => {}
            }
            let s = Session { prefix, csrf: csrf(&r) };
            check(r).await?;
            return Ok(slot.insert(s).clone());
        }
        Err(AppError::Router("this is not a UniFi controller".into()))
    }

    async fn request(&self, path: &str, body: Option<Value>) -> AppResult<Vec<Value>> {
        let s = self.session().await?;
        let url = format!("{}{}/api/s/{}/{path}", self.conn.base_url, s.prefix, self.conn.site);
        let mut r = match &body {
            Some(b) => self.http.post(url).json(b),
            None => self.http.get(url),
        };
        if let Some(t) = &s.csrf {
            r = r.header("x-csrf-token", t);
        }
        let r = r.send().await.map_err(net)?;
        let v: Value = check(r).await?.json().await.map_err(net)?;
        if v["meta"]["rc"] != "ok" {
            return Err(AppError::Router(v["meta"]["msg"].as_str().unwrap_or("unexpected reply").into()));
        }
        Ok(v["data"].as_array().cloned().unwrap_or_default())
    }
}

#[async_trait]
impl Router for Unifi {
    async fn identify(&self) -> AppResult<String> {
        let info = self.request("stat/sysinfo", None).await?;
        let version = info.first().and_then(|v| v["version"].as_str()).unwrap_or("?").to_string();
        Ok(format!("UniFi Network {version}, site {}", self.conn.site))
    }

    async fn blocked(&self) -> AppResult<HashSet<MacAddr>> {
        let users = self.request("rest/user", None).await?;
        Ok(users.iter().filter(|u| u["blocked"] == true).filter_map(|u| u["mac"].as_str()?.parse().ok()).collect())
    }

    async fn apply(&self, changes: &[(MacAddr, bool)]) -> AppResult<()> {
        for (mac, block) in changes {
            let cmd = if *block { "block-sta" } else { "unblock-sta" };
            self.request("cmd/stamgr", Some(json!({ "cmd": cmd, "mac": mac.to_string().to_lowercase() }))).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routers::{fake, RouterKind};

    async fn router(os: bool, password: &str) -> Unifi {
        let mut blocked = false;
        let (url, _) = fake::serve(move |r| {
            let ok = |d: Value| (200, "", json!({ "meta": { "rc": "ok" }, "data": d }).to_string());
            if r.path == "/api/auth/login" || r.path == "/api/login" {
                if os != (r.path == "/api/auth/login") {
                    return (404, "", "{}".into());
                }
                if !r.body.contains("\"pw\"") {
                    return (if os { 401 } else { 400 }, "", "{}".into());
                }
                return (200, "set-cookie: TOKEN=abc; Path=/\r\nx-csrf-token: t1\r\n", "{}".into());
            }
            let head = r.head.to_lowercase();
            assert!(head.contains("token=abc") && head.contains("x-csrf-token: t1"));
            let path = if os { r.path.strip_prefix("/proxy/network").unwrap() } else { &r.path };
            match path {
                "/api/s/default/stat/sysinfo" => ok(json!([{ "version": "9.0" }])),
                "/api/s/default/rest/user" => {
                    ok(json!([{ "mac": "dc:00:00:00:00:05", "blocked": blocked }, { "mac": "x" }]))
                }
                "/api/s/default/cmd/stamgr" => {
                    assert!(r.body.contains("dc:00:00:00:00:05"));
                    blocked = r.body.contains("\"block-sta\"");
                    ok(json!([]))
                }
                p => panic!("unexpected {p}"),
            }
        })
        .await;
        Unifi::new(Connection {
            kind: RouterKind::Unifi,
            base_url: url,
            username: "u".into(),
            password: password.into(),
            site: "default".into(),
            cert_sha256: None,
        })
        .unwrap()
    }

    #[tokio::test]
    async fn blocks_on_console_and_standalone() {
        let m = MacAddr([0xDC, 0, 0, 0, 0, 5]);
        for os in [true, false] {
            let r = router(os, "pw").await;
            assert_eq!(r.identify().await.unwrap(), "UniFi Network 9.0, site default");
            r.apply(&[(m, true)]).await.unwrap();
            assert_eq!(r.blocked().await.unwrap(), HashSet::from([m]));
            r.apply(&[(m, false)]).await.unwrap();
            assert!(r.blocked().await.unwrap().is_empty());
            assert_eq!(router(os, "bad").await.identify().await.unwrap_err().code(), "router_auth");
        }
    }
}
