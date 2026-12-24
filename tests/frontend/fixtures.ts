import type { Alert, Device, NetworkInterface, Settings } from "@/types";

export const device = (p: Partial<Device> = {}): Device => ({
  id: 1, ip: "192.168.1.5", otherIps: [], ipv6: [], mac: "DC:F8:B9:00:00:05", macRandomized: false, hostname: "printer",
  vendor: "Brother", name: null, description: "", category: "printer", trust: "unknown", groupName: null, owner: null, openPorts: [], osHint: null, onlineSince: 0,
  networkCidr: "192.168.1.0/24", method: "arp", confidence: "high", online: true, isGateway: false, isLocal: false,
  rttMs: null, firstSeen: 0, lastSeen: 0, tags: [],
  model: null, enrichment: { ssdp: null, snmp: null, http: [], mdnsServices: [], scannedAt: 0 }, ...p,
});
export const wifi: NetworkInterface = {
  id: "wifi", index: 7, name: "Wi-Fi", description: "", kind: "wifi", up: true, mac: null,
  ipv4: [{ address: "192.168.1.8", prefix: 24, netmask: "255.255.255.0", cidr: "192.168.1.0/24", duplicate: false }],
  ipv6: [], gateways: ["192.168.1.1"], dnsServers: [], linkSpeedBps: null, metric: 1, scanCidr: "192.168.1.0/24",
};
export const settings: Settings = {
  language: "vi", theme: "dark", interfaceId: null, monitoringEnabled: true, pollIntervalSecs: 30, offlineAfterMisses: 3,
  fullScanIntervalMins: 15, scanConcurrency: 128, scanRatePerSec: 200, scanTimeoutMs: 1000, scanRetries: 1, retentionDays: 90,
  quarantineNewDevices: false,
  portScanEnabled: true,
  desktopNotifications: true,
  webhookUrl: null,
  minimizeToTray: true,
  firstRun: false,
};
export const alert = (p: Partial<Alert> = {}): Alert => ({
  id: 1, at: 0, kind: "duplicate_ip", severity: "HIGH", evidence: { ip: "192.168.1.7" }, deviceId: null, acknowledged: false, ...p,
});
