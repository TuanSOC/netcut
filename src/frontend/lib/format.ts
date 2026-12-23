import type { Device } from "@/types";
import type { Lang } from "@/i18n";

const locale = (l: Lang) => (l === "vi" ? "vi-VN" : "en-US");

export function dateTime(ms: number, lang: Lang): string {
  return new Intl.DateTimeFormat(locale(lang), { dateStyle: "short", timeStyle: "medium" }).format(ms);
}

export function relative(ms: number, lang: Lang, now = Date.now()): string {
  const rtf = new Intl.RelativeTimeFormat(locale(lang), { numeric: "auto" });
  const s = Math.min(0, Math.round((ms - now) / 1000));
  if (s > -60) return rtf.format(0, "second");
  if (s > -3600) return rtf.format(Math.trunc(s / 60), "minute");
  if (s > -86400) return rtf.format(Math.trunc(s / 3600), "hour");
  return rtf.format(Math.trunc(s / 86400), "day");
}

function scaled(n: number, base: number, units: string[]): string {
  let i = 0;
  while (n >= base && i < units.length - 1) { n /= base; i++; }
  return `${n >= 100 || i === 0 ? Math.round(n) : n.toFixed(1)} ${units[i]}`;
}
export const bitrate = (bps: number) => scaled(bps, 1000, ["bps", "Kbps", "Mbps", "Gbps"]);
export const bytes = (n: number) => scaled(n, 1024, ["B", "KB", "MB", "GB", "TB"]);
export const number = (n: number, lang: Lang) => n.toLocaleString(locale(lang));

/** User's name first, then the hostname. */
export const deviceName = (d: Device): string | null => d.name ?? d.hostname;

/** Well-known ports the backend scans, for a readable service label. */
const SERVICE_NAMES: Record<number, string> = {
  22: "SSH", 53: "DNS", 80: "HTTP", 139: "NetBIOS", 443: "HTTPS", 445: "SMB", 515: "LPD",
  548: "AFP", 554: "RTSP", 631: "IPP", 1883: "MQTT", 3389: "RDP", 5000: "UPnP", 5900: "VNC",
  8080: "HTTP", 8443: "HTTPS", 9100: "JetDirect", 32400: "Plex", 62078: "iPhone",
};
export const serviceLabel = (port: number) => (SERVICE_NAMES[port] ? `${SERVICE_NAMES[port]} · ${port}` : String(port));

/** A coarse, human duration like "3 giờ" / "3 hr". */
export function duration(ms: number, lang: Lang): string {
  const total = Math.max(0, Math.round(ms / 1000));
  const d = Math.floor(total / 86400), h = Math.floor((total % 86400) / 3600), m = Math.floor((total % 3600) / 60);
  const vi = lang === "vi";
  const parts: string[] = [];
  if (d) parts.push(`${d} ${vi ? "ngày" : d === 1 ? "day" : "days"}`);
  if (h) parts.push(`${h} ${vi ? "giờ" : h === 1 ? "hr" : "hrs"}`);
  if (!d && m) parts.push(`${m} ${vi ? "phút" : m === 1 ? "min" : "mins"}`);
  return parts.join(" ") || (vi ? "dưới 1 phút" : "under a minute");
}

export const ipToInt = (ip: string) => ip.split(".").reduce((n, p) => n * 256 + Number(p), 0);
export const intToIp = (n: number) => [24, 16, 8, 0].map((s) => Math.floor(n / 2 ** s) % 256).join(".");
