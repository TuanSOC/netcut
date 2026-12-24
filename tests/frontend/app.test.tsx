import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import App from "@/App";
import { useApp } from "@/stores/app";
import type { ScanProgress } from "@/types";
import { alert, device, settings, wifi } from "./fixtures";

const ipc = vi.hoisted(() => ({
  replies: {} as Record<string, unknown>,
  handlers: {} as Record<string, (e: { payload: unknown }) => void>,
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: ipc.invoke }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, fn: (e: { payload: unknown }) => void) => { ipc.handlers[name] = fn; return () => {}; },
}));

const initial = useApp.getState();
beforeEach(() => {
  useApp.setState(initial, true);
  ipc.replies = {
    get_settings: settings, list_interfaces: { interfaces: [wifi], activeId: "wifi" }, list_devices: [], list_alerts: [],
    list_scans: [], scan_progress: null, live_traffic: [], app_info: { version: "0", dataDir: "C:\\data" }, start_scan: "s1", list_routers: [], list_access: [], list_audit: [], device_latency: [], device_history: [],
    cut_status: { installed: true, version: "Npcap 1.80", elevated: true }, list_cuts: [],
    get_network_timeline: [], get_top_talkers: [], check_update: null,
    nmap_status: { installed: true, version: "Nmap version 7.99", path: "C:\\Program Files (x86)\\Nmap\\nmap.exe" },
  };
  ipc.invoke.mockImplementation(async (cmd: string) => {
    const r = ipc.replies[cmd];
    if (r && typeof r === "object" && "code" in r) throw r;
    return r;
  });
});
const nav = (name: RegExp) => userEvent.click(within(screen.getByRole("navigation")).getByRole("button", { name }));

it("invites a first scan and starts it", async () => {
  render(<App />);
  expect(await screen.findByText("Chưa quét mạng này")).toBeVisible();
  await userEvent.click(screen.getAllByRole("button", { name: "Quét mạng" }).at(-1)!);
  expect(ipc.invoke).toHaveBeenCalledWith("start_scan", { request: { cidr: null } });
});

it("shows progress from events and can stop", async () => {
  render(<App />);
  await screen.findByText("Chưa quét mạng này");
  const p: ScanProgress = { id: "s1", cidr: "192.168.1.0/24", total: 254, scanned: 100, found: 3, latest: null };
  act(() => ipc.handlers["scan:progress"]({ payload: p }));
  expect(screen.getByText("100/254 địa chỉ, tìm thấy 3")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Dừng quét" }));
  expect(ipc.invoke).toHaveBeenCalledWith("cancel_scan", undefined);
});

it("explains a missing network", async () => {
  ipc.replies.list_interfaces = { interfaces: [], activeId: null };
  render(<App />);
  expect(await screen.findByText(/Kết nối Wi-Fi hoặc cắm cáp/)).toBeVisible();
});

it("shows a load failure and recovers", async () => {
  ipc.replies.list_devices = { code: "database", message: "locked" };
  render(<App />);
  expect(await screen.findByText(/Lỗi cơ sở dữ liệu: locked/)).toBeVisible();
  ipc.replies.list_devices = [];
  await userEvent.click(screen.getByRole("button", { name: "Thử lại" }));
  expect(await screen.findByText("Chưa quét mạng này")).toBeVisible();
});

it("filters devices, switches language and edits a device", async () => {
  ipc.replies.list_devices = [device(), device({ id: 2, ip: "192.168.1.6", hostname: "tv", mac: null })];
  render(<App />);
  await screen.findByText("Bản đồ địa chỉ");
  await nav(/Thiết bị/);
  await userEvent.type(await screen.findByRole("searchbox"), "printer");
  expect(screen.queryByText("tv")).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "English" }));
  expect(await screen.findByRole("columnheader", { name: "Device name" })).toBeVisible();

  await userEvent.dblClick(screen.getByText("192.168.1.5"));
  await userEvent.click(await screen.findByRole("tab", { name: "Edit" }));
  await userEvent.type(screen.getByLabelText("Device name"), "Office printer");
  await userEvent.click(screen.getByRole("button", { name: "Save changes" }));
  await waitFor(() => expect(ipc.invoke).toHaveBeenCalledWith("update_device", {
    id: 1, update: expect.objectContaining({ name: "Office printer", category: "printer" }),
  }));
});

it("reports a rejected range in plain words", async () => {
  ipc.replies.start_scan = { code: "public_range", message: "8.8.8.0/24" };
  render(<App />);
  await screen.findByText("Chưa quét mạng này");
  await nav(/Quét mạng/);
  await userEvent.type(await screen.findByLabelText("Dải địa chỉ (CIDR)"), "8.8.8.0/24");
  await userEvent.click(screen.getAllByRole("button", { name: "Quét mạng" }).at(-1)!);
  expect(ipc.invoke).toHaveBeenCalledWith("start_scan", { request: { cidr: "8.8.8.0/24" } });
  expect(await screen.findByText(/Chỉ quét được dải mạng nội bộ/)).toBeVisible();
});

it("adds live alerts and opens every page", async () => {
  ipc.replies.list_devices = [device({ isGateway: true })];
  render(<App />);
  await screen.findByText("Bản đồ địa chỉ");
  act(() => ipc.handlers["alert:new"]({ payload: alert() }));
  await nav(/Cảnh báo/);
  expect((await screen.findAllByText("Trùng địa chỉ IP")).length).toBeGreaterThan(0);
  for (const [name, text] of [[/Sơ đồ/, /Kéo thả thiết bị/], [/Lưu lượng/, "Nguồn dữ liệu"], [/Lịch sử/, "Chưa có lần quét nào."], [/Cài đặt/, "C:\\data"]] as const) {
    await nav(name);
    expect(await screen.findByText(text)).toBeVisible();
  }
});
