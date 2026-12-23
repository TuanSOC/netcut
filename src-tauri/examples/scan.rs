//! Diagnostic: scans the active subnet with the real prober and prints the result.
//! `cargo run --example scan`. Touches neither the database nor the UI.

use std::{sync::Arc, time::Instant};

use lan_manager_pro_lib::{
    network::{
        discovery::{sweep, SweepOptions, WindowsProber},
        interface,
    },
    utils::{oui, subnet},
};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() {
    let all = interface::list().expect("interfaces");
    for i in &all {
        println!("{:<8} up={:<5} {:<28} {:?} gw={:?}", format!("{:?}", i.kind), i.up, i.name, i.scan_cidr, i.gateways);
    }
    let i = interface::select(&all, None).expect("no usable network");
    let (_, net) = i.primary_ipv4().expect("no IPv4");
    println!("\nscanning {net} via {}", i.name);
    let prober = WindowsProber { if_index: i.index, on_link: i.on_link(), timeout_ms: 1000, resolve_names: true, scan_ports: true };
    let opts = SweepOptions { concurrency: 128, rate_per_sec: 200, retries: 1 };
    let start = Instant::now();
    let r = sweep(Arc::new(prober), &subnet::hosts(&net), opts, &CancellationToken::new(), |_| {}).await;
    for o in &r.found {
        let vendor = o.mac.as_ref().and_then(oui::vendor).unwrap_or("-");
        println!(
            "{:<15} {:<9} {:>5} {:?} {vendor} {:?}",
            o.ip,
            o.method,
            o.rtt_ms.map_or("-".into(), |r| r.to_string()),
            o.mac,
            o.hostname
        );
    }
    println!("{} of {} in {:.1?}", r.found.len(), r.scanned.len(), start.elapsed());
}
