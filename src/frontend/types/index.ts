// Mirrors src-tauri/src/models/mod.rs.
export type InterfaceKind = "ethernet" | "wifi" | "vpn" | "virtual" | "loopback" | "other";
export interface IpAssignment { address: string; prefix: number; netmask: string | null; cidr: string; duplicate: boolean }
export interface NetworkInterface {
  id: string; index: number; name: string; description: string; kind: InterfaceKind; up: boolean;
  mac: string | null; ipv4: IpAssignment[]; ipv6: IpAssignment[]; gateways: string[]; dnsServers: string[];
  linkSpeedBps: number | null; metric: number; scanCidr: string | null;
}
export interface InterfaceList { interfaces: NetworkInterface[]; activeId: string | null }

export const CATEGORIES = ["computer", "laptop", "smartphone", "router", "printer", "iot", "server", "unknown"] as const;
export type Category = (typeof CATEGORIES)[number];
export const TRUST = ["unknown", "trusted", "flagged"] as const;
export type Trust = (typeof TRUST)[number];
export interface Device {
  id: number; ip: string; otherIps: string[]; ipv6: string[]; mac: string | null; macRandomized: boolean;
  hostname: string | null; vendor: string | null; name: string | null; description: string;
  category: Category; trust: Trust; groupName: string | null; owner: string | null; openPorts: number[]; osHint: string | null; onlineSince: number; networkCidr: string; method: string;
  confidence: "high" | "medium" | "low"; online: boolean; isGateway: boolean; isLocal: boolean;
  rttMs: number | null; firstSeen: number; lastSeen: number; tags: string[];
  model: string | null; enrichment: Enrichment;
}
export interface SsdpInfo {
  server: string | null; deviceType: string | null; friendlyName: string | null;
  manufacturer: string | null; modelName: string | null; modelNumber: string | null;
}
export interface SnmpInfo { sysName: string | null; sysDescr: string | null; uptime: string | null }
export interface HttpBanner { port: number; server: string | null; title: string | null }
export interface Enrichment {
  ssdp: SsdpInfo | null; snmp: SnmpInfo | null; http: HttpBanner[]; mdnsServices: string[]; scannedAt: number;
}
export interface DeviceUpdate {
  name: string | null; description: string; category: Category; trust: Trust; groupName: string | null; owner: string | null; tags: string[];
}
export interface DeviceEvent { id: number; at: number; kind: string; ip: string | null; mac: string | null; detail: string | null }

export const SEVERITIES = ["CRITICAL", "HIGH", "MEDIUM", "LOW", "INFO"] as const;
export type Severity = (typeof SEVERITIES)[number];
export interface Alert {
  id: number; at: number; kind: string; severity: Severity; evidence: Record<string, unknown>;
  deviceId: number | null; acknowledged: boolean;
}
export interface ScanSession {
  id: string; cidr: string; interfaceName: string; origin: "manual" | "monitor";
  status: "running" | "completed" | "cancelled" | "failed" | "interrupted";
  startedAt: number; finishedAt: number | null; hostsTotal: number; hostsScanned: number;
  hostsFound: number; newDevices: number; error: string | null;
}
export interface ScanProgress { id: string; cidr: string; total: number; scanned: number; found: number; latest: string | null }
export interface ScanRequest { interfaceId?: string | null; cidr?: string | null }
export interface Settings {
  language: "vi" | "en"; theme: "dark" | "light"; interfaceId: string | null; monitoringEnabled: boolean;
  pollIntervalSecs: number; offlineAfterMisses: number; fullScanIntervalMins: number; scanConcurrency: number;
  scanRatePerSec: number; scanTimeoutMs: number; scanRetries: number; retentionDays: number;
  quarantineNewDevices: boolean;
  portScanEnabled: boolean;
  desktopNotifications: boolean;
  webhookUrl: string | null;
  minimizeToTray: boolean;
  firstRun: boolean;
}
export interface TrafficPoint { at: number; rxBps: number; txBps: number }
export interface TrafficSample extends TrafficPoint {
  interfaceId: string; rxBytes: number; txBytes: number; rxPackets: number; txPackets: number;
  linkBps: number; utilization: number | null;
}
export interface LatencyPoint { at: number; rttMs: number }
export type RouterKind = "mikrotik" | "openwrt" | "unifi";
export interface RouterInfo {
  id: number; kind: RouterKind; networkCidr: string; baseUrl: string; username: string; site: string;
  certSha256: string | null; identity: string; lastOkAt: number | null; lastError: string | null;
}
export interface RouterInput {
  kind: RouterKind; baseUrl: string; username: string; password: string; site: string; certSha256: string | null;
}
export type PolicyMode = "blocked" | "quarantined" | "allowed_until" | "scheduled" | "open";
/** `days`: bit 0 is Monday. Minutes count from local midnight. */
export interface Policy { mode: PolicyMode; until: number | null; days: number; startMin: number; endMin: number }
export interface Access extends Policy {
  deviceId: number; reason: string; actor: string; updatedAt: number;
  /** `blocked` is what the router last reported, not what was asked for. */
  state: "pending" | "confirmed" | "failed"; blocked: boolean; error: string | null; checkedAt: number | null;
}
export interface AuditEntry {
  id: number; at: number; actor: string; action: string; deviceId: number | null; target: string; reason: string;
  policyBefore: string | null; policyAfter: string | null; result: "pending" | "confirmed" | "failed"; error: string | null; undone: boolean;
}
export interface AppInfo { version: string; dataDir: string }
export interface PcapStatus { installed: boolean; version: string | null; elevated: boolean }
export interface CutInfo {
  deviceId: number; victimIp: string; victimMac: string; gatewayIp: string; gatewayMac: string;
  startedAt: number; actor: string;
}
export type NmapProfile = "quick" | "deep";
export interface NmapStatus { installed: boolean; version: string | null; path: string | null }
export interface NmapPort {
  port: number; protocol: string; state: string;
  service: string | null; product: string | null; version: string | null; extraInfo: string | null;
}
export interface NmapOsMatch { name: string; accuracy: number }
export interface NmapResult {
  deviceId: number; ip: string; profile: NmapProfile; hostname: string | null;
  ports: NmapPort[]; osMatches: NmapOsMatch[]; elapsedMs: number; scannedAt: number;
}
export interface WolResult { sent: boolean; cameOnline: boolean; elapsedMs: number | null }
export interface TimelinePoint { at: number; count: number }
export interface DeviceTraffic { id: number; deviceId: number; at: number; rxDelta: number; txDelta: number }
export interface TopTalker { deviceId: number; name: string | null; ip: string; totalRx: number; totalTx: number }
export interface Schedule {
  id: number; deviceId: number; action: "cut" | "block"; cronDays: number;
  startMin: number; endMin: number; enabled: boolean; createdAt: number;
}
export interface NewSchedule {
  deviceId: number; action: "cut" | "block"; cronDays: number; startMin: number; endMin: number;
}
export interface DnsQuery {
  id: number; deviceId: number; domain: string; queryType: string;
  count: number; firstSeen: number; lastSeen: number;
}
export interface WebhookTestResult { status: number }
export type ExportKind = "csv" | "json" | "backup";
export interface AppError { code: string; message: string }
