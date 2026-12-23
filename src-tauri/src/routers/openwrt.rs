//! OpenWrt through ubus over HTTP (uhttpd-mod-ubus, installed with LuCI).
//! Changes use `apply` with rollback: unless this app confirms afterwards, the
//! router restores its previous configuration by itself.

use std::{collections::HashSet, time::Duration};

use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};

use super::{
    http::{check, net, pinned_client},
    Connection, Router,
};
use crate::utils::{
    error::{AppError, AppResult},
    mac::MacAddr,
};

const NO_SESSION: &str = "00000000000000000000000000000000";
const PREFIX: &str = "lmp_block_";
const ROLLBACK_SECS: u32 = 30;

pub struct OpenWrt {
    http: Client,
    conn: Connection,
}

fn section(mac: &MacAddr) -> String {
    format!("{PREFIX}{}", mac.to_string().replace(':', "").to_lowercase())
}

fn rule(mac: &MacAddr) -> Value {
    json!({
        "name": format!("LAN Manager Pro block {mac}"), "src": "*", "dest": "*", "proto": "all",
        "src_mac": mac.to_string(), "target": "REJECT", "enabled": "1",
    })
}

impl OpenWrt {
    pub fn new(conn: Connection) -> AppResult<Self> {
        Ok(Self { http: pinned_client(&conn)?, conn })
    }

    async fn call(&self, sid: &str, object: &str, method: &str, args: Value) -> AppResult<Value> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "call", "params": [sid, object, method, args] });
        let r = self.http.post(format!("{}/ubus", self.conn.base_url)).json(&body).send().await.map_err(net)?;
        if r.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(AppError::Router("ubus over HTTP is missing; install uhttpd-mod-ubus".into()));
        }
        let v: Value = check(r).await?.json().await.map_err(net)?;
        if let Some(e) = v.get("error") {
            // -32001 session not found, -32002 access denied
            return Err(match e["code"].as_i64() {
                Some(-32002 | -32001) => AppError::RouterAuth,
                _ => AppError::Router(format!("{object}.{method}: {}", e["message"].as_str().unwrap_or("error"))),
            });
        }
        match v["result"][0].as_i64() {
            Some(0) => Ok(v["result"][1].clone()),
            Some(6) => Err(AppError::RouterAuth), // UBUS_STATUS_PERMISSION_DENIED
            code => Err(AppError::Router(format!("{object}.{method}: ubus status {code:?}"))),
        }
    }

    async fn login(&self) -> AppResult<String> {
        let args = json!({ "username": self.conn.username, "password": self.conn.password });
        let v = self.call(NO_SESSION, "session", "login", args).await?;
        v["ubus_rpc_session"].as_str().map(String::from).ok_or(AppError::RouterAuth)
    }

    /// Our sections: MAC and whether the rule is complete and enabled.
    async fn rules(&self, sid: &str) -> AppResult<Vec<(MacAddr, bool)>> {
        let v = self.call(sid, "uci", "get", json!({ "config": "firewall" })).await?;
        let Some(sections) = v["values"].as_object() else { return Ok(vec![]) };
        Ok(sections
            .iter()
            .filter(|(name, _)| name.starts_with(PREFIX))
            .filter_map(|(_, s)| {
                let mac: MacAddr = s["src_mac"].as_str()?.parse().ok()?;
                let want = rule(&mac);
                let same = ["src", "dest", "proto", "target"].iter().all(|k| s[*k] == want[*k]);
                Some((mac, same && s["enabled"] != "0"))
            })
            .collect())
    }
}

#[async_trait]
impl Router for OpenWrt {
    async fn identify(&self) -> AppResult<String> {
        let sid = self.login().await?;
        // Reading the firewall proves the account may manage it.
        self.rules(&sid).await?;
        let v = self.call(&sid, "system", "board", json!({})).await?;
        let model = v["model"].as_str().unwrap_or("?");
        Ok(format!("{model}, {}", v["release"]["description"].as_str().unwrap_or("OpenWrt")))
    }

    async fn blocked(&self) -> AppResult<HashSet<MacAddr>> {
        let sid = self.login().await?;
        Ok(self.rules(&sid).await?.into_iter().filter(|r| r.1).map(|r| r.0).collect())
    }

    async fn apply(&self, changes: &[(MacAddr, bool)]) -> AppResult<()> {
        let sid = self.login().await?;
        let rules = self.rules(&sid).await?;
        let mut dirty = false;
        for (mac, block) in changes {
            let old = rules.iter().find(|r| r.0 == *mac);
            if *block && old.is_some_and(|r| r.1) {
                continue;
            }
            let name = section(mac);
            if old.is_some() {
                self.call(&sid, "uci", "delete", json!({ "config": "firewall", "section": name })).await?;
                dirty = true;
            }
            if *block {
                let args = json!({ "config": "firewall", "type": "rule", "name": name, "values": rule(mac) });
                self.call(&sid, "uci", "add", args).await?;
                dirty = true;
            }
        }
        if !dirty {
            return Ok(());
        }
        self.call(&sid, "uci", "apply", json!({ "rollback": true, "timeout": ROLLBACK_SECS })).await?;
        // The firewall reload can interrupt us briefly; the router waits.
        let mut last = Ok(());
        for _ in 0..5 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            last = self.call(&sid, "uci", "confirm", json!({})).await.map(|_| ());
            if last.is_ok() {
                break;
            }
        }
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routers::{fake, RouterKind};

    async fn router(confirm_works: bool) -> (OpenWrt, std::sync::Arc<std::sync::Mutex<Vec<fake::Request>>>) {
        let mut live = json!({ "cfg01": { ".type": "rule", "name": "Allow-DHCP", "src_mac": "AA:00:00:00:00:01" } });
        let mut staged = live.clone();
        let mut applied = live.clone();
        let (url, log) = fake::serve(move |r| {
            let v: Value = serde_json::from_str(&r.body).unwrap();
            let p = &v["params"];
            let (sid, method, a) = (p[0].as_str().unwrap(), p[2].as_str().unwrap(), &p[3]);
            let ok = |d: Value| (200, "", json!({ "jsonrpc": "2.0", "id": 1, "result": [0, d] }).to_string());
            if method == "login" {
                return if a["password"] == "pw" {
                    ok(json!({ "ubus_rpc_session": "s1" }))
                } else {
                    (200, "", json!({ "jsonrpc": "2.0", "id": 1, "result": [6] }).to_string())
                };
            }
            assert_eq!(sid, "s1");
            match method {
                "get" => return ok(json!({ "values": live })),
                "board" => return ok(json!({ "model": "X", "release": { "description": "OpenWrt 24.10" } })),
                "add" => staged[a["name"].as_str().unwrap()] = a["values"].clone(),
                "delete" => {
                    staged.as_object_mut().unwrap().remove(a["section"].as_str().unwrap());
                }
                "apply" => {
                    assert_eq!(a["rollback"], true);
                    applied = staged.clone();
                }
                "confirm" if confirm_works => live = applied.clone(),
                "confirm" => return (200, "", json!({ "result": [5] }).to_string()),
                m => panic!("unexpected {m}"),
            }
            (200, "", json!({ "jsonrpc": "2.0", "id": 1, "result": [0] }).to_string())
        })
        .await;
        let conn = Connection {
            kind: RouterKind::Openwrt,
            base_url: url,
            username: "root".into(),
            password: "pw".into(),
            site: String::new(),
            cert_sha256: None,
        };
        (OpenWrt::new(conn).unwrap(), log)
    }

    #[tokio::test]
    async fn blocks_in_one_confirmed_apply() {
        let (a, b) = (MacAddr([0xDC, 0, 0, 0, 0, 5]), MacAddr([0xDC, 0, 0, 0, 0, 6]));
        let (r, log) = router(true).await;
        assert_eq!(r.identify().await.unwrap(), "X, OpenWrt 24.10");
        r.apply(&[(a, true), (b, true)]).await.unwrap();
        assert_eq!(r.blocked().await.unwrap(), HashSet::from([a, b]));
        r.apply(&[(a, true)]).await.unwrap(); // nothing to do, no reload
        let applies = log.lock().unwrap().iter().filter(|r| r.body.contains("\"apply\"")).count();
        assert_eq!(applies, 1);
        r.apply(&[(a, false)]).await.unwrap();
        assert_eq!(r.blocked().await.unwrap(), HashSet::from([b]));
    }

    #[tokio::test]
    async fn unconfirmed_change_is_an_error() {
        let (r, _) = router(false).await;
        let m = MacAddr([0xDC, 0, 0, 0, 0, 5]);
        assert_eq!(r.apply(&[(m, true)]).await.unwrap_err().code(), "router");
        assert!(r.blocked().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn wrong_password() {
        let (mut r, _) = router(true).await;
        r.conn.password = "no".into();
        assert_eq!(r.identify().await.unwrap_err().code(), "router_auth");
    }
}
