//! Everything that touches the network or Windows networking APIs. Nothing here
//! knows about Tauri or the database.

pub mod alerts;
pub mod arp;
pub mod arp_frame;
pub mod banner;
pub mod discovery;
pub mod dns;
pub mod dns_capture;
pub mod icmp;
pub mod identify;
pub mod interface;
pub mod monitoring;
pub mod names;
pub mod nmap;
pub mod npcap;
pub mod ports;
pub mod snmp;
pub mod ssdp;
pub mod traffic;
pub mod web;
pub mod wol;
mod win;
