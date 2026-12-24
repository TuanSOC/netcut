import { create } from "zustand";
import { api, on, toAppError } from "@/services/api";
import type {
  Access, Alert, AppError, CutInfo, NmapProfile, NmapResult, NmapStatus, PcapStatus, RouterInfo, Device, NetworkInterface, ScanProgress, ScanSession, Settings, TrafficSample,
} from "@/types";

export const PAGES = ["overview", "devices", "scanner", "topology", "access", "traffic", "alerts", "history", "settings"] as const;
export type Page = (typeof PAGES)[number];

const LIVE_POINTS = 150;

interface AppState {
  page: Page;
  accessTab: "policies" | "cut" | "audit" | "router" | "schedules";
  ready: boolean;
  error: AppError | null;
  settings: Settings | null;
  interfaces: NetworkInterface[];
  activeId: string | null;
  devices: Device[];
  alerts: Alert[];
  routers: RouterInfo[];
  access: Access[];
  pcap: PcapStatus | null;
  cuts: CutInfo[];
  nmap: NmapStatus | null;
  nmapResults: Record<number, NmapResult>;
  nmapScanning: Record<number, boolean>;
  scans: ScanSession[];
  scan: ScanProgress | null;
  traffic: Record<string, TrafficSample[]>;
  selectedDevice: number | null;
  go(page: Page): void;
  setAccessTab(tab: "policies" | "cut" | "audit" | "router" | "schedules"): void;
  openRouterConnect(): void;
  select(id: number | null): void;
  load(): Promise<void>;
  refreshDevices(): Promise<void>;
  refreshInterfaces(): Promise<void>;
  refreshAlerts(): Promise<void>;
  refreshAccess(): Promise<void>;
  refreshCuts(): Promise<void>;
  runNmapScan(id: number, profile?: NmapProfile): Promise<NmapResult>;
  saveSettings(patch: Partial<Settings>): Promise<void>;
  startScan(cidr?: string): Promise<void>;
}

export const useApp = create<AppState>((set, get) => ({
  page: "overview",
  accessTab: "policies",
  ready: false,
  error: null,
  settings: null,
  interfaces: [],
  activeId: null,
  devices: [],
  alerts: [],
  routers: [],
  access: [],
  pcap: null,
  cuts: [],
  nmap: null,
  nmapResults: {},
  nmapScanning: {},
  scans: [],
  scan: null,
  traffic: {},
  selectedDevice: null,

  go: (page) => set({ page }),
  setAccessTab: (accessTab) => set({ accessTab }),
  openRouterConnect: () => set({ page: "access", accessTab: "router", selectedDevice: null }),
  select: (selectedDevice) => set({ selectedDevice }),

  async load() {
    set({ error: null });
    try {
      // Settings first, so that even an error screen uses the right language.
      set({ settings: await api.getSettings() });
      const [list, devices, alerts, scans, scan, routers, access, pcap, cuts, nmap] = await Promise.all([
        api.listInterfaces(), api.listDevices(), api.listAlerts(), api.listScans(), api.scanProgress(),
        api.listRouters(), api.listAccess(), api.cutStatus(), api.listCuts(), api.nmapStatus(),
      ]);
      const traffic = list.activeId ? { [list.activeId]: await api.liveTraffic(list.activeId) } : {};
      set({ ...list, devices, alerts, scans, scan, routers, access, pcap: pcap ?? null, cuts: cuts ?? [], nmap: nmap ?? null, traffic, ready: true });
    } catch (e) {
      set({ error: toAppError(e) });
    }
  },
  async refreshDevices() { set({ devices: await api.listDevices() }); },
  async refreshInterfaces() { set(await api.listInterfaces()); },
  async refreshAccess() {
    const [routers, access] = await Promise.all([api.listRouters(), api.listAccess()]);
    set({ routers, access });
  },
  async refreshCuts() { set({ cuts: await api.listCuts() }); },
  async runNmapScan(id, profile = "quick") {
    set((s) => ({ nmapScanning: { ...s.nmapScanning, [id]: true } }));
    try {
      const result = await api.nmapScanDevice(id, profile);
      set((s) => ({ nmapResults: { ...s.nmapResults, [id]: result } }));
      return result;
    } finally {
      set((s) => ({ nmapScanning: { ...s.nmapScanning, [id]: false } }));
    }
  },
  async refreshAlerts() { set({ alerts: await api.listAlerts() }); },

  async saveSettings(patch) {
    const current = get().settings;
    if (!current) return;
    const next = { ...current, ...patch };
    await api.saveSettings(next);
    set({ settings: next });
    if ("interfaceId" in patch) await get().refreshInterfaces();
  },
  async startScan(cidr) {
    const id = await api.startScan({ cidr: cidr?.trim() || null });
    // A progress event may already have arrived.
    if (get().scan?.id !== id) set({ scan: await api.scanProgress() });
  },
}));

export interface EventHandlers { onAlert(a: Alert): void; onScanFinished(s: ScanSession): void }

/** Connects backend events to the store. Returns the cleanup function. */
export function subscribe(h: EventHandlers): () => void {
  const { getState: get, setState: set } = useApp;
  const quiet = (p: Promise<void>) => p.catch((e) => console.error("refresh failed", e));
  const subs = [
    on("scan:progress", (scan) => set({ scan })),
    on("scan:finished", (s) => {
      set((st) => ({ scan: null, scans: [s, ...st.scans.filter((x) => x.id !== s.id)] }));
      h.onScanFinished(s);
    }),
    on("devices:changed", () => quiet(get().refreshDevices())),
    on("interfaces:changed", () => quiet(get().refreshInterfaces())),
    on("access:changed", () => quiet(get().refreshAccess())),
    on("cuts:changed", () => quiet(get().refreshCuts())),
    on("alert:new", (a) => {
      set((st) => ({ alerts: [a, ...st.alerts.filter((x) => x.id !== a.id)].slice(0, 500) }));
      h.onAlert(a);
    }),
    on("traffic:sample", (samples) =>
      set((st) => {
        const traffic = { ...st.traffic };
        for (const s of samples) traffic[s.interfaceId] = [...(traffic[s.interfaceId] ?? []), s].slice(-LIVE_POINTS);
        return { traffic };
      })),
  ];
  return () => subs.forEach((s) => void s.then((off) => off()));
}
