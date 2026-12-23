use serde::ser::{Serialize, SerializeStruct, Serializer};

pub type AppResult<T> = Result<T, AppError>;

/// Every failure that can cross the IPC boundary. The UI translates `code`;
/// `message` is English detail for logs and bug reports.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("invalid CIDR: {0}")]
    InvalidCidr(String),
    #[error("only private address ranges can be scanned: {0}")]
    PublicRange(String),
    #[error("range has {hosts} hosts, the limit is {limit}")]
    RangeTooLarge { hosts: u64, limit: u64 },
    #[error("no usable network connection")]
    NoNetwork,
    #[error("a scan is already running")]
    ScanRunning,
    #[error("the router rejected the user name or password")]
    RouterAuth,
    #[error("cannot reach the router: {0}")]
    RouterUnreachable(String),
    #[error("the router's certificate is not the one that was approved")]
    RouterCertificate,
    #[error("the router answered with an error: {0}")]
    Router(String),
    #[error("no router is connected for this network")]
    NoRouter,
    #[error("remove its access policies first")]
    PolicyActive,
    #[error("this device cannot be blocked: {0}")]
    Protected(&'static str),
    #[error("the policy has changed since this action")]
    UndoConflict,
    #[error("Npcap is not installed")]
    NpcapMissing,
    #[error("Npcap needs administrator rights")]
    NpcapDenied,
    #[error("Npcap error: {0}")]
    Npcap(String),
    #[error("the device is not on the active network")]
    NetworkMismatch,
    #[error("cannot cut on this network: {0}")]
    CutUnavailable(&'static str),
    #[error("the device is still cut: restore its connection first")]
    CutActive,
    #[error("Nmap is not installed")]
    NmapMissing,
    #[error("Nmap error: {0}")]
    Nmap(String),
    #[error("cannot wake: device has no MAC address")]
    WolNoMac,
    #[error("cannot wake the gateway")]
    WolGateway,
    #[error("cannot wake this computer")]
    WolLocal,
    #[error("wake-on-LAN send failed: {0}")]
    WolSend(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{api} failed with Windows error {code}")]
    Windows { api: &'static str, code: u32 },
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "invalid_input",
            Self::InvalidCidr(_) => "invalid_cidr",
            Self::PublicRange(_) => "public_range",
            Self::RangeTooLarge { .. } => "range_too_large",
            Self::NoNetwork => "no_network",
            Self::ScanRunning => "scan_running",
            Self::RouterAuth => "router_auth",
            Self::RouterUnreachable(_) => "router_unreachable",
            Self::RouterCertificate => "router_certificate",
            Self::Router(_) => "router",
            Self::NoRouter => "no_router",
            Self::PolicyActive => "policy_active",
            Self::Protected(_) => "protected",
            Self::UndoConflict => "undo_conflict",
            Self::NpcapMissing => "npcap_missing",
            Self::NpcapDenied => "npcap_denied",
            Self::Npcap(_) => "npcap",
            Self::NetworkMismatch => "network_mismatch",
            Self::CutUnavailable(_) => "cut_unavailable",
            Self::CutActive => "cut_active",
            Self::WolNoMac => "wol_no_mac",
            Self::WolGateway => "wol_gateway",
            Self::WolLocal => "wol_local",
            Self::WolSend(_) => "wol_send",
            Self::NmapMissing => "nmap_missing",
            Self::Nmap(_) => "nmap",
            Self::NotFound(_) => "not_found",
            Self::Windows { .. } => "windows_api",
            Self::Database(_) | Self::Migration(_) => "database",
            Self::Io(_) => "io",
            Self::Internal(_) => "internal",
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        Self::Internal(e.to_string())
    }
}

impl From<csv::Error> for AppError {
    fn from(e: csv::Error) -> Self {
        Self::Internal(e.to_string())
    }
}

impl From<tokio::task::JoinError> for AppError {
    fn from(e: tokio::task::JoinError) -> Self {
        Self::Internal(e.to_string())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_with_stable_code() {
        let e = AppError::RangeTooLarge { hosts: 65534, limit: 4096 };
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["code"], "range_too_large");
        assert!(v["message"].as_str().unwrap().contains("65534"));
    }
}
