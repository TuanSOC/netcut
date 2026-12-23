//! Access policies and their enforcement through the administrator's router.
//!
//! The database holds the intent; `reconcile` makes the router match it and
//! records what the router then reports. Nothing here assumes success.

use std::{collections::HashMap, sync::Arc, time::Duration};

use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};
use tokio::time::sleep;

use super::{active_interface, AppEvent, Core};
use crate::{
    database::access::{self as db, Access, NewAudit, Policy, RouterRow},
    models::Device,
    routers::{self, Connection, Router, RouterKind},
    utils::{
        error::{AppError, AppResult},
        mac::MacAddr,
        now_ms,
        secret::{protect, unprotect, windows_user},
    },
};

const CHECK_EVERY: Duration = Duration::from_secs(30);
const SYSTEM: &str = "system";
const DAY_MIN: i64 = 24 * 60;

/// Whether the device should be blocked at this moment.
pub fn should_block<Tz: TimeZone>(p: &Policy, now: &DateTime<Tz>) -> bool {
    let ms = now.timestamp_millis();
    match p.mode.as_str() {
        "blocked" | "quarantined" => p.until.is_none_or(|u| ms < u),
        "allowed_until" => p.until.is_some_and(|u| ms >= u),
        "scheduled" => {
            let minute = i64::from(now.hour() * 60 + now.minute());
            let today = i64::from(now.weekday().num_days_from_monday());
            let on = |day: i64| p.days >> day.rem_euclid(7) & 1 == 1;
            if p.start_min == p.end_min {
                on(today)
            } else if p.start_min < p.end_min {
                on(today) && (p.start_min..p.end_min).contains(&minute)
            } else {
                // Crosses midnight: the early hours belong to yesterday's window.
                (on(today) && minute >= p.start_min) || (on(today - 1) && minute < p.end_min)
            }
        }
        _ => false,
    }
}

/// The policy has nothing left to do once the device is unblocked.
fn is_over(p: &Policy, now: i64) -> bool {
    p.mode == "open" || (matches!(p.mode.as_str(), "blocked" | "quarantined") && p.until.is_some_and(|u| now >= u))
}

fn validate(p: &Policy, now: i64) -> AppResult<()> {
    let future = p.until.is_some_and(|u| u > now);
    let window =
        (1..=127).contains(&p.days) && (0..DAY_MIN).contains(&p.start_min) && (0..DAY_MIN).contains(&p.end_min);
    let ok = match p.mode.as_str() {
        "blocked" => p.until.is_none() || future,
        "allowed_until" => future,
        "scheduled" => window && p.until.is_none(),
        "open" => true,
        _ => false, // quarantine is only ever set by the app
    };
    if ok {
        Ok(())
    } else {
        Err(AppError::InvalidInput("policy".into()))
    }
}

fn protected(d: &Device) -> AppResult<()> {
    if d.is_gateway {
        Err(AppError::Protected("gateway"))
    } else if d.is_local {
        Err(AppError::Protected("this computer"))
    } else if d.mac.is_none() {
        Err(AppError::Protected("no MAC address"))
    } else {
        Ok(())
    }
}

/// Sets one policy on several devices: all of them or none.
pub async fn set(core: &Core, ids: &[i64], policy: &Policy, reason: &str) -> AppResult<()> {
    let now = now_ms();
    validate(policy, now)?;
    let reason = reason.trim();
    if ids.is_empty() || ids.len() > 1000 || reason.chars().count() > 300 {
        return Err(AppError::InvalidInput("devices or reason".into()));
    }
    write(core, ids, policy, reason, &windows_user(), if policy.mode == "open" { "unblock" } else { "set_policy" })
        .await
}

async fn write(core: &Core, ids: &[i64], policy: &Policy, reason: &str, actor: &str, action: &str) -> AppResult<()> {
    let now = now_ms();
    let devices = crate::database::devices::list(&core.pool).await?;
    let networks: Vec<String> = db::routers(&core.pool).await?.into_iter().map(|r| r.network_cidr).collect();
    let _guard = core.access_lock.lock().await;
    let mut tx = core.pool.begin().await?;
    for id in ids {
        let d = devices.iter().find(|d| d.id == *id).ok_or_else(|| AppError::NotFound(format!("device {id}")))?;
        if policy.mode != "open" {
            protected(d)?;
        }
        if !networks.contains(&d.network_cidr) {
            return Err(AppError::NoRouter);
        }
        let before = db::get_policy(&mut tx, *id).await?;
        if policy.mode == "open" && before.is_none() {
            continue;
        }
        db::put_policy(&mut tx, *id, policy, reason, actor, now).await?;
        // A newer action replaces one the router never confirmed.
        sqlx::query(
            "UPDATE audit_log SET result = 'failed', error = 'replaced' WHERE device_id = ? AND result = 'pending'",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        let a = NewAudit {
            at: now,
            actor,
            action,
            device_id: *id,
            reason,
            before: before.as_ref(),
            after: Some(policy),
            result: "pending",
        };
        db::audit(&mut tx, a).await?;
    }
    tx.commit().await?;
    core.sink.emit(AppEvent::AccessChanged);
    core.access_wake.notify_one();
    Ok(())
}

/// Restores the policy from before an action, if nothing changed it since.
pub async fn undo(core: &Core, audit_id: i64) -> AppResult<()> {
    let entry: db::AuditEntry = sqlx::query_as("SELECT * FROM audit_log WHERE id = ?")
        .bind(audit_id)
        .fetch_optional(&core.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("action".into()))?;
    let device = entry.device_id.ok_or_else(|| AppError::NotFound("device".into()))?;
    let newest: Option<i64> = sqlx::query_scalar("SELECT MAX(id) FROM audit_log WHERE device_id = ?")
        .bind(device)
        .fetch_one(&core.pool)
        .await?;
    if entry.undone || newest != Some(audit_id) {
        return Err(AppError::UndoConflict);
    }
    let open = Policy { mode: "open".into(), until: None, days: 127, start_min: 0, end_min: 0 };
    let before = entry.policy_before.as_deref().map(serde_json::from_str::<Policy>).transpose()?.unwrap_or(open);
    if is_over(&before, now_ms()) && before.mode != "open" {
        return Err(AppError::UndoConflict);
    }
    write(core, &[device], &before, "", &windows_user(), "undo").await?;
    sqlx::query("UPDATE audit_log SET undone = 1 WHERE id = ?").bind(audit_id).execute(&core.pool).await?;
    Ok(())
}

/// Applies the quarantine setting to devices that just appeared.
pub async fn quarantine(core: &Core, ids: &[i64]) -> AppResult<()> {
    if ids.is_empty() || !core.settings().quarantine_new_devices {
        return Ok(());
    }
    let policy = Policy { mode: "quarantined".into(), until: None, days: 127, start_min: 0, end_min: 0 };
    for id in ids {
        match write(core, &[*id], &policy, "", SYSTEM, "quarantine").await {
            // Networks without a router, and gateways, are simply left alone.
            Err(AppError::NoRouter | AppError::Protected(_)) => {}
            r => r?,
        }
    }
    Ok(())
}

pub async fn enforce_loop(core: Arc<Core>) {
    loop {
        if let Err(e) = enforce(&core).await {
            tracing::warn!(error = %e, "access enforcement failed");
        }
        tokio::select! {
            _ = core.shutdown.cancelled() => return,
            _ = core.access_wake.notified() => {}
            _ = sleep(CHECK_EVERY) => {}
        }
    }
}

fn open_router(r: &RouterRow) -> AppResult<Arc<dyn Router>> {
    let kind: RouterKind = serde_json::from_value(r.kind.clone().into())?;
    routers::connect(Connection {
        kind,
        base_url: r.base_url.clone(),
        username: r.username.clone(),
        password: unprotect(&r.secret)?,
        site: r.site.clone(),
        cert_sha256: r.cert_sha256.clone(),
    })
}

async fn enforce(core: &Core) -> AppResult<()> {
    let policies = db::list(&core.pool).await?;
    if policies.is_empty() {
        return Ok(());
    }
    // The router's private address may belong to someone else's router on
    // another network, so nothing is sent unless we are on its network.
    let Ok(here) = active_interface(core.settings().interface_id.as_deref()).await else { return Ok(()) };
    for r in db::routers(&core.pool).await? {
        if here.scan_cidr.as_deref() != Some(&r.network_cidr) {
            continue;
        }
        let done = match open_router(&r) {
            Ok(router) => reconcile(core, &r, router.as_ref(), &Local::now()).await,
            Err(e) => fail(core, &r, &e).await,
        };
        done?;
    }
    Ok(())
}

async fn rows(core: &Core, r: &RouterRow) -> AppResult<Vec<(Access, MacAddr)>> {
    let devices: HashMap<i64, Device> = crate::database::devices::list(&core.pool)
        .await?
        .into_iter()
        .filter(|d| d.network_cidr == r.network_cidr)
        .map(|d| (d.id, d))
        .collect();
    let list = db::list(&core.pool).await?;
    Ok(list
        .into_iter()
        .filter_map(|a| {
            let mac = devices.get(&a.device_id)?.mac.as_ref()?.parse().ok()?;
            Some((a, mac))
        })
        .collect())
}

/// Records that the router could not be used. Policies keep their last known state.
async fn fail(core: &Core, r: &RouterRow, e: &AppError) -> AppResult<()> {
    let text = e.to_string();
    if r.last_error.as_deref() != Some(&text) {
        tracing::warn!(router = r.id, error = %text, "router not usable");
    }
    db::router_result(&core.pool, r.id, Some(&text), now_ms()).await?;
    for (a, _) in rows(core, r).await? {
        sqlx::query("UPDATE access_policies SET state = 'pending', error = ? WHERE device_id = ?")
            .bind(&text)
            .bind(a.device_id)
            .execute(&core.pool)
            .await?;
    }
    core.sink.emit(AppEvent::AccessChanged);
    Ok(())
}

pub async fn reconcile<Tz: TimeZone>(
    core: &Core,
    r: &RouterRow,
    router: &dyn Router,
    now: &DateTime<Tz>,
) -> AppResult<()> {
    let _guard = core.access_lock.lock().await;
    let rows = rows(core, r).await?;
    if rows.is_empty() {
        return Ok(());
    }
    let ms = now.timestamp_millis();
    let want: Vec<bool> = rows.iter().map(|(a, _)| should_block(&a.policy, now)).collect();
    let attempt = async {
        let before = router.blocked().await?;
        let changes: Vec<_> = rows
            .iter()
            .zip(&want)
            .filter(|((_, m), w)| before.contains(m) != **w)
            .map(|((_, m), w)| (*m, *w))
            .collect();
        if changes.is_empty() {
            return Ok((before, None));
        }
        let error = router.apply(&changes).await.err();
        // Read back even after an error: part of the change may have worked.
        Ok::<_, AppError>((router.blocked().await?, error))
    };
    let (actual, error) = match attempt.await {
        Ok(v) => v,
        Err(e) => return fail(core, r, &e).await,
    };

    let mut changed = false;
    let mut tx = core.pool.begin().await?;
    for ((a, mac), want) in rows.iter().zip(want) {
        let blocked = actual.contains(mac);
        let ok = blocked == want;
        let state = if ok { "confirmed" } else { "failed" };
        let text =
            (!ok).then(|| error.as_ref().map_or("the router did not confirm the change".into(), |e| e.to_string()));
        changed |= a.state != state || a.blocked != blocked || a.error != text;
        sqlx::query("UPDATE audit_log SET result = ?, error = ? WHERE device_id = ? AND result = 'pending'")
            .bind(state)
            .bind(&text)
            .bind(a.device_id)
            .execute(&mut *tx)
            .await?;
        // Changes nobody clicked for (schedule, expiry, a rule removed on the router).
        if a.state == "confirmed" && ok && a.blocked != blocked {
            let action = if blocked { "auto_block" } else { "auto_unblock" };
            let audit = NewAudit {
                at: ms,
                actor: SYSTEM,
                action,
                device_id: a.device_id,
                reason: &a.reason,
                before: Some(&a.policy),
                after: Some(&a.policy),
                result: "confirmed",
            };
            db::audit(&mut tx, audit).await?;
        }
        if ok && !blocked && is_over(&a.policy, ms) {
            sqlx::query("DELETE FROM access_policies WHERE device_id = ?").bind(a.device_id).execute(&mut *tx).await?;
            changed = true;
        } else {
            sqlx::query(
                "UPDATE access_policies SET state = ?, blocked = ?, error = ?, checked_at = ? WHERE device_id = ?",
            )
            .bind(state)
            .bind(blocked)
            .bind(&text)
            .bind(ms)
            .bind(a.device_id)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    db::router_result(&core.pool, r.id, error.map(|e| e.to_string()).as_deref(), ms).await?;
    if changed || r.last_error.is_some() {
        core.sink.emit(AppEvent::AccessChanged);
    }
    Ok(())
}

pub struct NewRouter {
    pub kind: RouterKind,
    pub base_url: String,
    pub username: String,
    pub password: String,
    pub site: String,
    pub cert_sha256: Option<String>,
}

/// Signs in, and stores the router for the current network only if that works.
pub async fn add_router(core: &Core, n: NewRouter) -> AppResult<()> {
    let base_url = routers::parse_base_url(&n.base_url)?;
    if n.username.is_empty() || n.username.len() > 128 || n.password.len() > 256 {
        return Err(AppError::InvalidInput("user name or password".into()));
    }
    let here = active_interface(core.settings().interface_id.as_deref()).await?;
    let network_cidr = here.scan_cidr.ok_or(AppError::NoNetwork)?;
    let site = if n.site.trim().is_empty() { "default".to_string() } else { n.site.trim().to_string() };
    let secret = protect(&n.password)?;
    let conn = Connection {
        kind: n.kind,
        base_url: base_url.clone(),
        username: n.username.clone(),
        password: n.password,
        site: site.clone(),
        cert_sha256: n.cert_sha256.clone(),
    };
    let identity = routers::connect(conn)?.identify().await?;
    let row = RouterRow {
        id: 0,
        kind: n.kind.as_str().into(),
        network_cidr,
        base_url,
        username: n.username,
        secret,
        site,
        cert_sha256: n.cert_sha256,
        identity,
        last_ok_at: Some(now_ms()),
        last_error: None,
    };
    db::save_router(&core.pool, &row).await?;
    tracing::info!(kind = %row.kind, network = %row.network_cidr, "router connected");
    core.access_wake.notify_one();
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, sync::Mutex};

    use async_trait::async_trait;
    use chrono::Utc;

    use super::*;
    use crate::{database::memory, models::Settings, services::EventSink};

    struct Quiet;
    impl EventSink for Quiet {
        fn emit(&self, _: AppEvent) {}
    }

    /// Mode: works, ignores changes, or unreachable.
    #[derive(Default)]
    struct Fake {
        rules: Mutex<HashSet<MacAddr>>,
        ignores: bool,
        dead: Mutex<bool>,
    }
    #[async_trait]
    impl Router for Fake {
        async fn identify(&self) -> AppResult<String> {
            Ok("fake".into())
        }
        async fn blocked(&self) -> AppResult<HashSet<MacAddr>> {
            if *self.dead.lock().unwrap() {
                return Err(AppError::RouterUnreachable("down".into()));
            }
            Ok(self.rules.lock().unwrap().clone())
        }
        async fn apply(&self, changes: &[(MacAddr, bool)]) -> AppResult<()> {
            if !self.ignores {
                let mut r = self.rules.lock().unwrap();
                for (m, b) in changes {
                    if *b {
                        r.insert(*m)
                    } else {
                        r.remove(m)
                    };
                }
            }
            Ok(())
        }
    }

    fn policy(mode: &str) -> Policy {
        Policy { mode: mode.into(), until: None, days: 127, start_min: 0, end_min: 0 }
    }

    fn t(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    /// Devices: 1 gateway, 2 and 3 ordinary, 4 on a network without a router.
    async fn setup() -> (Arc<Core>, RouterRow) {
        let core = Core::new(memory().await, Arc::new(Quiet)).await.unwrap();
        for (id, net, gw) in
            [(1, "10.0.0.0/24", true), (2, "10.0.0.0/24", false), (3, "10.0.0.0/24", false), (4, "10.9.0.0/24", false)]
        {
            sqlx::query(
                "INSERT INTO devices (id, identity_key, ip, mac, network_cidr, method, confidence, is_gateway, first_seen, last_seen)
                 VALUES (?1, ?1, '10.0.0.' || ?1, 'DC:00:00:00:00:0' || ?1, ?2, 'arp', 'high', ?3, 0, 0)",
            )
            .bind(id)
            .bind(net)
            .bind(gw)
            .execute(&core.pool)
            .await
            .unwrap();
        }
        let row = RouterRow {
            id: 0,
            kind: "mikrotik".into(),
            network_cidr: "10.0.0.0/24".into(),
            base_url: "http://10.0.0.1".into(),
            username: "u".into(),
            secret: vec![1],
            site: "default".into(),
            cert_sha256: None,
            identity: "x".into(),
            last_ok_at: None,
            last_error: None,
        };
        db::save_router(&core.pool, &row).await.unwrap();
        let row = db::routers(&core.pool).await.unwrap().remove(0);
        (core, row)
    }

    async fn access(core: &Core, id: i64) -> Option<Access> {
        db::list(&core.pool).await.unwrap().into_iter().find(|a| a.device_id == id)
    }

    #[test]
    fn schedule_across_midnight() {
        // 2026-12-21 is a Monday. Monday only, 22:00 to 06:00.
        let p = Policy { days: 1, start_min: 22 * 60, end_min: 6 * 60, ..policy("scheduled") };
        assert!(!should_block(&p, &t("2026-12-21T05:00:00Z")), "belongs to Sunday's window");
        assert!(!should_block(&p, &t("2026-12-21T21:59:00Z")));
        assert!(should_block(&p, &t("2026-12-21T22:00:00Z")));
        assert!(should_block(&p, &t("2026-12-22T05:59:00Z")));
        assert!(!should_block(&p, &t("2026-12-22T06:00:00Z")));
        assert!(!should_block(&p, &t("2026-12-22T22:30:00Z")));
        let day = Policy { days: 1 << 6, ..policy("scheduled") };
        assert!(should_block(&day, &t("2026-12-27T12:00:00Z")) && !should_block(&day, &t("2026-12-28T12:00:00Z")));
    }

    #[test]
    fn expiry_works_both_ways() {
        let now = t("2026-12-21T12:00:00Z");
        let at = |mode: &str, off: i64| Policy { until: Some(now.timestamp_millis() + off), ..policy(mode) };
        assert!(should_block(&at("blocked", 1), &now) && !should_block(&at("blocked", 0), &now));
        assert!(!should_block(&at("allowed_until", 1), &now) && should_block(&at("allowed_until", 0), &now));
    }

    #[tokio::test]
    async fn block_is_confirmed_by_the_router_then_removed() {
        let (core, r) = setup().await;
        let router = Fake::default();
        set(&core, &[2, 3], &policy("blocked"), " khách ").await.unwrap();
        let a = access(&core, 2).await.unwrap();
        assert_eq!((a.state.as_str(), a.blocked, a.reason.as_str()), ("pending", false, "khách"));
        reconcile(&core, &r, &router, &Utc::now()).await.unwrap();
        let a = access(&core, 2).await.unwrap();
        assert_eq!((a.state.as_str(), a.blocked), ("confirmed", true));
        assert_eq!(crate::database::devices::delete(&core.pool, 2).await.unwrap_err().code(), "policy_active");
        assert_eq!(db::delete_router(&core.pool, r.id).await.unwrap_err().code(), "policy_active");

        set(&core, &[2, 3], &policy("open"), "").await.unwrap();
        reconcile(&core, &r, &router, &Utc::now()).await.unwrap();
        assert!(access(&core, 2).await.is_none() && router.rules.lock().unwrap().is_empty());
        let log = db::list_audit(&core.pool, 9).await.unwrap();
        assert!(log.len() == 4 && log.iter().all(|e| e.result == "confirmed" && !e.actor.is_empty()));
        db::delete_router(&core.pool, r.id).await.unwrap();
    }

    #[tokio::test]
    async fn never_claims_success_without_confirmation() {
        let (core, r) = setup().await;
        set(&core, &[2], &policy("blocked"), "").await.unwrap();
        reconcile(&core, &r, &Fake { ignores: true, ..Default::default() }, &Utc::now()).await.unwrap();
        let a = access(&core, 2).await.unwrap();
        assert!(a.state == "failed" && !a.blocked && a.error.is_some());

        let router = Fake::default();
        reconcile(&core, &r, &router, &Utc::now()).await.unwrap();
        assert!(access(&core, 2).await.unwrap().blocked, "retried on the next pass");
        *router.dead.lock().unwrap() = true;
        set(&core, &[2], &policy("open"), "").await.unwrap();
        reconcile(&core, &r, &router, &Utc::now()).await.unwrap();
        let a = access(&core, 2).await.unwrap();
        assert_eq!((a.state.as_str(), a.blocked), ("pending", true), "still blocked as far as we know");
        assert!(db::routers(&core.pool).await.unwrap()[0].last_error.is_some());
    }

    #[tokio::test]
    async fn protects_gateway_and_needs_a_router() {
        let (core, _) = setup().await;
        let b = policy("blocked");
        assert_eq!(set(&core, &[2, 1], &b, "").await.unwrap_err().code(), "protected");
        assert!(access(&core, 2).await.is_none(), "all or nothing");
        assert_eq!(set(&core, &[4], &b, "").await.unwrap_err().code(), "no_router");
        assert!(set(&core, &[2], &policy("quarantined"), "").await.is_err());
        assert!(set(&core, &[2], &Policy { until: Some(1), ..b }, "").await.is_err());
    }

    #[tokio::test]
    async fn temporary_block_ends_by_itself() {
        let (core, r) = setup().await;
        let router = Fake::default();
        let until = now_ms() + 60_000;
        set(&core, &[2], &Policy { until: Some(until), ..policy("blocked") }, "").await.unwrap();
        reconcile(&core, &r, &router, &Utc::now()).await.unwrap();
        assert!(access(&core, 2).await.unwrap().blocked);
        reconcile(&core, &r, &router, &Utc.timestamp_millis_opt(until).unwrap()).await.unwrap();
        assert!(access(&core, 2).await.is_none() && router.rules.lock().unwrap().is_empty());
        assert_eq!(db::list_audit(&core.pool, 1).await.unwrap()[0].action, "auto_unblock");
    }

    #[tokio::test]
    async fn undo_restores_the_previous_policy_once() {
        let (core, r) = setup().await;
        let router = Fake::default();
        set(&core, &[2], &policy("blocked"), "").await.unwrap();
        let first = db::list_audit(&core.pool, 1).await.unwrap()[0].id;
        reconcile(&core, &r, &router, &Utc::now()).await.unwrap();
        set(&core, &[2], &policy("open"), "").await.unwrap();
        let second = db::list_audit(&core.pool, 1).await.unwrap()[0].id;
        assert_eq!(undo(&core, first).await.unwrap_err().code(), "undo_conflict");
        reconcile(&core, &r, &router, &Utc::now()).await.unwrap();
        undo(&core, second).await.unwrap();
        reconcile(&core, &r, &router, &Utc::now()).await.unwrap();
        assert!(access(&core, 2).await.unwrap().blocked);
        assert_eq!(undo(&core, second).await.unwrap_err().code(), "undo_conflict");
    }

    #[tokio::test]
    async fn quarantine_is_opt_in() {
        let (core, _) = setup().await;
        quarantine(&core, &[2]).await.unwrap();
        assert!(access(&core, 2).await.is_none());
        core.save_settings(Settings { quarantine_new_devices: true, ..Default::default() }).await.unwrap();
        quarantine(&core, &[1, 2, 4]).await.unwrap();
        let all = db::list(&core.pool).await.unwrap();
        assert_eq!(all.iter().map(|a| (a.device_id, a.policy.mode.as_str())).collect::<Vec<_>>(), [(2, "quarantined")]);
    }
}
