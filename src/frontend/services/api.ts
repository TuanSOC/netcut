import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  Access, Alert, AppError, AuditEntry, CutInfo, DeviceTraffic, DnsQuery, LatencyPoint, NewSchedule, NmapProfile, NmapResult, NmapStatus, PcapStatus, Policy, RouterInfo, RouterInput, AppInfo, Device, DeviceEvent, DeviceUpdate, ExportKind, InterfaceList,
  ScanProgress, ScanRequest, ScanSession, Schedule, Settings, TimelinePoint, TopTalker, TrafficPoint, TrafficSample, WolResult,
} from "@/types";

/** Every rejection reaches callers as { code, message }. */
export function toAppError(e: unknown): AppError {
  if (e && typeof e === "object" && "code" in e && "message" in e) return e as AppError;
  return { code: "internal", message: e instanceof Error ? e.message : String(e) };
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toAppError(e);
  }
}

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  listInterfaces: () => call<InterfaceList>("list_interfaces"),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  startScan: (request: ScanRequest) => call<string>("start_scan", { request }),
  cancelScan: () => call<boolean>("cancel_scan"),
  scanProgress: () => call<ScanProgress | null>("scan_progress"),
  listScans: () => call<ScanSession[]>("list_scans"),
  listDevices: () => call<Device[]>("list_devices"),
  updateDevice: (id: number, update: DeviceUpdate) => call<void>("update_device", { id, update }),
  deleteDevice: (id: number) => call<void>("delete_device", { id }),
  deviceHistory: (id: number) => call<DeviceEvent[]>("device_history", { id }),
  listAlerts: () => call<Alert[]>("list_alerts"),
  acknowledgeAlerts: (id: number | null) => call<number>("acknowledge_alerts", { id }),
  liveTraffic: (interfaceId: string) => call<TrafficSample[]>("live_traffic", { interfaceId }),
  trafficHistory: (interfaceId: string, minutes: number) =>
    call<TrafficPoint[]>("traffic_history", { interfaceId, minutes }),
deviceLatency: (id: number) => call<LatencyPoint[]>("device_latency", { id }),
  listRouters: () => call<RouterInfo[]>("list_routers"),
  probeRouter: (baseUrl: string) => call<{ baseUrl: string; certSha256: string | null }>("probe_router", { baseUrl }),
  addRouter: (router: RouterInput) => call<void>("add_router", { router }),
  removeRouter: (id: number) => call<void>("remove_router", { id }),
  listAccess: () => call<Access[]>("list_access"),
  setAccess: (ids: number[], policy: Policy, reason: string) => call<void>("set_access", { ids, policy, reason }),
  listAudit: () => call<AuditEntry[]>("list_audit"),
  undoAccess: (id: number) => call<void>("undo_access", { id }),
  cutStatus: () => call<PcapStatus>("cut_status"),
  listCuts: () => call<CutInfo[]>("list_cuts"),
  cutDevices: (ids: number[]) => call<void>("cut_devices", { ids }),
  restoreDevices: (ids: number[]) => call<void>("restore_devices", { ids }),
  restoreAllCuts: () => call<void>("restore_all_cuts"),
  nmapStatus: () => call<NmapStatus>("nmap_status"),
  nmapScanDevice: (id: number, profile: NmapProfile = "quick") =>
    call<NmapResult>("nmap_scan_device", { id, profile }),
  exportData: (kind: ExportKind) => call<string | null>("export_data", { kind }),
  wakeDevice: (id: number) => call<WolResult>("wake_device", { id }),
  getDeviceTraffic: (deviceId: number, hours: number) =>
    call<DeviceTraffic[]>("get_device_traffic", { deviceId, hours }),
  getTopTalkers: (hours: number, limit: number) =>
    call<TopTalker[]>("get_top_talkers", { hours, limit }),
  getNetworkTimeline: (range: string) =>
    call<TimelinePoint[]>("get_network_timeline", { range }),
  deviceDns: (deviceId: number, limit?: number) =>
    call<DnsQuery[]>("device_dns", { deviceId, limit: limit ?? 50 }),
  deviceEnrich: (id: number) => call<Device>("device_enrich", { id }),
  checkUpdate: () => call<string | null>("check_update"),
  installUpdate: () => call<void>("install_update"),
  testWebhook: (url: string) => call<number>("test_webhook", { url }),
  listSchedules: () => call<Schedule[]>("list_schedules"),
  addSchedule: (schedule: NewSchedule) => call<Schedule>("add_schedule", { schedule }),
  toggleSchedule: (id: number, enabled: boolean) => call<void>("toggle_schedule", { id, enabled }),
  deleteSchedule: (id: number) => call<void>("delete_schedule", { id }),
};

interface Events {
  "scan:progress": ScanProgress;
  "scan:finished": ScanSession;
  "devices:changed": null;
  "alert:new": Alert;
  "interfaces:changed": null;
  "access:changed": null;
  "cuts:changed": null;
  "traffic:sample": TrafficSample[];
  "device-traffic:updated": null;
  "schedules:changed": null;
}

export function on<K extends keyof Events>(name: K, fn: (payload: Events[K]) => void): Promise<UnlistenFn> {
  return listen<Events[K]>(name, (e) => fn(e.payload));
}
