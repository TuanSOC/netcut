//! RouterOS 7 REST API. Blocks live in the raw table, which the router checks
//! before connection tracking and FastTrack, so open connections stop as well.

use std::collections::HashSet;

use async_trait::async_trait;
use reqwest::{Client, Method, StatusCode};
use serde_json::{json, Value};

use super::{
    http::{check, net, pinned_client},
    Connection, Router,
};
use crate::utils::{
    error::{AppError, AppResult},
    mac::MacAddr,
};

const MARK: &str = "LAN Manager Pro block ";
/// IPv6 needs its own rule, or a blocked device would simply use IPv6.
const V4: &str = "ip/firewall/raw";
const V6: &str = "ipv6/firewall/raw";

pub struct Mikrotik {
    http: Client,
    conn: Connection,
}

struct Rule {
    id: String,
    mac: MacAddr,
    active: bool,
}

impl Mikrotik {
    pub fn new(conn: Connection) -> AppResult<Self> {
        Ok(Self { http: pinned_client(&conn)?, conn })
    }

    async fn send(&self, m: Method, path: &str, body: Option<Value>) -> AppResult<reqwest::Response> {
        let mut r = self
            .http
            .request(m, format!("{}/rest/{path}", self.conn.base_url))
            .basic_auth(&self.conn.username, Some(&self.conn.password));
        if let Some(b) = body {
            r = r.json(&b);
        }
        r.send().await.map_err(net)
    }

    /// Our own rules. `None` if the router has no such menu (IPv6 switched off).
    async fn rules(&self, menu: &str) -> AppResult<Option<Vec<Rule>>> {
        let r = self.send(Method::GET, menu, None).await?;
        if menu == V6 && matches!(r.status(), StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST) {
            return Ok(None);
        }
        let list: Vec<Value> = check(r).await?.json().await.map_err(net)?;
        let get = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        Ok(Some(
            list.iter()
                .filter_map(|v| {
                    let mac: MacAddr = get(v, "comment").strip_prefix(MARK)?.parse().ok()?;
                    let active = get(v, "disabled") != "true"
                        && get(v, "invalid") != "true"
                        && get(v, "action") == "drop"
                        && get(v, "chain") == "prerouting"
                        && get(v, "src-mac-address").parse() == Ok(mac);
                    Some(Rule { id: get(v, ".id"), mac, active })
                })
                .collect(),
        ))
    }
}

#[async_trait]
impl Router for Mikrotik {
    async fn identify(&self) -> AppResult<String> {
        let r = self.send(Method::GET, "system/resource", None).await?;
        if r.status() == StatusCode::NOT_FOUND {
            return Err(AppError::Router("no REST API; RouterOS 7.1 or later is required".into()));
        }
        let v: Value = check(r).await?.json().await.map_err(net)?;
        let s = |k: &str| v[k].as_str().unwrap_or("?").to_string();
        Ok(format!("MikroTik {}, RouterOS {}", s("board-name"), s("version")))
    }

    async fn blocked(&self) -> AppResult<HashSet<MacAddr>> {
        let active = |r: Vec<Rule>| r.into_iter().filter(|r| r.active).map(|r| r.mac).collect::<HashSet<_>>();
        let v4 = active(self.rules(V4).await?.unwrap_or_default());
        Ok(match self.rules(V6).await? {
            Some(v6) => v4.intersection(&active(v6)).copied().collect(),
            None => v4,
        })
    }

    async fn apply(&self, changes: &[(MacAddr, bool)]) -> AppResult<()> {
        for menu in [V4, V6] {
            let Some(rules) = self.rules(menu).await? else { continue };
            for (mac, block) in changes {
                let mine: Vec<_> = rules.iter().filter(|r| r.mac == *mac).collect();
                if *block && mine.iter().any(|r| r.active) {
                    continue;
                }
                for r in mine {
                    let res = self.send(Method::DELETE, &format!("{menu}/{}", r.id), None).await?;
                    if res.status() != StatusCode::NOT_FOUND {
                        check(res).await?;
                    }
                }
                if *block {
                    let rule = json!({
                        "chain": "prerouting", "action": "drop",
                        "src-mac-address": mac.to_string(), "comment": format!("{MARK}{mac}"),
                    });
                    check(self.send(Method::PUT, menu, Some(rule)).await?).await?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routers::{fake, RouterKind};

    fn conn(base_url: String) -> Connection {
        Connection {
            kind: RouterKind::Mikrotik,
            base_url,
            username: "admin".into(),
            password: "pw".into(),
            site: String::new(),
            cert_sha256: None,
        }
    }

    /// Behaves like the documented API: string values, 204 on delete.
    async fn router(ipv6: bool) -> (Mikrotik, std::sync::Arc<std::sync::Mutex<Vec<fake::Request>>>) {
        let foreign = json!({ ".id": "*1", "comment": "my own rule", "action": "drop", "chain": "prerouting",
                              "src-mac-address": "AA:00:00:00:00:09", "disabled": "false" });
        let mut rows: Vec<(String, Value)> = vec![(V4.into(), foreign)];
        let mut next = 2;
        let (url, log) = fake::serve(move |r| {
            let path = r.path.trim_start_matches("/rest/");
            if !ipv6 && path.starts_with("ipv6") {
                return (400, "", r#"{"error":400,"message":"no such command"}"#.into());
            }
            match r.method.as_str() {
                "GET" => {
                    let l: Vec<_> = rows.iter().filter(|(m, _)| m == path).map(|(_, v)| v.clone()).collect();
                    (200, "", Value::from(l).to_string())
                }
                "PUT" => {
                    let mut v: Value = serde_json::from_str(&r.body).unwrap();
                    v[".id"] = format!("*{next}").into();
                    v["disabled"] = "false".into();
                    next += 1;
                    rows.push((path.into(), v.clone()));
                    (201, "", v.to_string())
                }
                _ => {
                    let (menu, id) = path.rsplit_once('/').unwrap();
                    rows.retain(|(m, v)| !(m == menu && v[".id"] == id));
                    (204, "", String::new())
                }
            }
        })
        .await;
        (Mikrotik::new(conn(url)).unwrap(), log)
    }

    #[tokio::test]
    async fn blocks_both_protocols_and_leaves_foreign_rules() {
        let m = MacAddr([0xDC, 0, 0, 0, 0, 5]);
        for ipv6 in [true, false] {
            let (r, log) = router(ipv6).await;
            assert!(r.blocked().await.unwrap().is_empty(), "foreign rules are not ours");
            r.apply(&[(m, true)]).await.unwrap();
            r.apply(&[(m, true)]).await.unwrap(); // no second rule
            assert_eq!(r.blocked().await.unwrap(), HashSet::from([m]));
            r.apply(&[(m, false)]).await.unwrap();
            assert!(r.blocked().await.unwrap().is_empty());
            let log = log.lock().unwrap();
            let count = |m: &str| log.iter().filter(|r| r.method == m).count();
            let menus = if ipv6 { 2 } else { 1 };
            assert_eq!((count("PUT"), count("DELETE")), (menus, menus));
            assert!(!log.iter().any(|r| r.method == "DELETE" && r.path.ends_with("*1")));
            assert!(log[0].head.to_lowercase().contains("authorization: basic ywrtaw46chc="));
        }
    }

    #[tokio::test]
    async fn reports_bad_password_and_dead_router() {
        let (url, _) = fake::serve(|_| (401, "", "{}".into())).await;
        assert_eq!(Mikrotik::new(conn(url)).unwrap().identify().await.unwrap_err().code(), "router_auth");
        let dead = Mikrotik::new(conn("http://127.0.0.1:1".into())).unwrap();
        assert_eq!(dead.blocked().await.unwrap_err().code(), "router_unreachable");
    }
}
