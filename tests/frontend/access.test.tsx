import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { AccessState, canControl, minutes, policyText, clock } from "@/components/access-dialog";
import { translate, type T } from "@/i18n";
import AccessPage from "@/pages/access";
import Devices from "@/pages/devices";
import { useApp } from "@/stores/app";
import type { Access, RouterInfo } from "@/types";
import { device, settings, wifi } from "./fixtures";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const router: RouterInfo = { id: 1, kind: "mikrotik", networkCidr: "192.168.1.0/24", baseUrl: "https://192.168.1.1", username: "admin", site: "default", certSha256: "AB", identity: "MikroTik", lastOkAt: null, lastError: null };
const access = (p: Partial<Access>): Access => ({ deviceId: 1, mode: "blocked", until: null, days: 127, startMin: 0, endMin: 0, reason: "", actor: "me", updatedAt: 0, state: "confirmed", blocked: true, error: null, checkedAt: 0, ...p });
const t: T = (k, p) => translate("en", k, p);

beforeEach(() => {
  invoke.mockImplementation(async (c: string) => (c === "probe_router" ? { baseUrl: "https://192.168.1.1", certSha256: "ABCD" } : []));
  useApp.setState({ settings: { ...settings, language: "en" }, interfaces: [wifi], activeId: "wifi", routers: [router], access: [], pcap: { installed: true, version: "Npcap 1.80", elevated: true }, cuts: [], devices: [], page: "devices", accessTab: "policies" });
});

it("never offers to block the gateway, this computer or uncovered networks", () => {
  expect(canControl(device(), [router])).toBe(true);
  for (const p of [{ isGateway: true }, { isLocal: true }, { mac: null }, { networkCidr: "10.0.0.0/24" }]) expect(canControl(device(p), [router])).toBe(false);
});

it("says blocked only when the router confirmed it", () => {
  const { rerender } = render(<AccessState access={access({ state: "pending", blocked: false })} />);
  expect(screen.getByText("Waiting for router")).toBeVisible();
  rerender(<AccessState access={access({ state: "failed" })} />);
  expect(screen.queryByText("Blocked")).toBeNull();
  rerender(<AccessState access={access({})} />);
  expect(screen.getByText("Blocked")).toBeVisible();
});

it("describes schedules", () => {
  expect(clock(minutes("06:05"))).toBe("06:05");
  expect(policyText(t, "en", access({ mode: "scheduled", days: 0b100001, startMin: 1320, endMin: 360 }))).toBe("Blocked Mon, Sat, 22:00 to 06:00");
});

it("blocks a selection of devices", async () => {
  useApp.setState({ devices: [device(), device({ id: 2, ip: "192.168.1.6" }), device({ id: 3, ip: "192.168.1.1", isGateway: true })] });
  render(<Devices />);
  await userEvent.click(screen.getByRole("checkbox", { name: "Select all" }));
  expect(screen.getByText("2 devices selected")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Block access" }));
  await userEvent.type(screen.getByLabelText("Reason"), "guest");
  await userEvent.click(screen.getByRole("button", { name: "Apply" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_access", { ids: [1, 2], reason: "guest", policy: { mode: "blocked", until: null, days: 127, startMin: 0, endMin: 0 } }));
});

it("disconnects and reconnects a device directly from the devices table", async () => {
  useApp.setState({ devices: [device(), device({ id: 3, ip: "192.168.1.1", isGateway: true })] });
  const { rerender } = render(<Devices />);
  expect(screen.queryByRole("button", { name: "Disconnect: 192.168.1.1" })).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "Disconnect: 192.168.1.5" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_access", { ids: [1], reason: "", policy: { mode: "blocked", until: null, days: 127, startMin: 0, endMin: 0 } }));

  act(() => useApp.setState({ access: [access({ deviceId: 1 })] }));
  rerender(<Devices />);
  await userEvent.click(screen.getByRole("button", { name: "Reconnect: 192.168.1.5" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_access", { ids: [1], reason: "", policy: { mode: "open", until: null, days: 127, startMin: 0, endMin: 0 } }));
});

it("uses ARP cut directly when disconnecting without a router", async () => {
  useApp.setState({ routers: [], devices: [device(), device({ id: 3, ip: "192.168.1.1", isGateway: true })] });
  const { rerender } = render(<Devices />);
  expect(screen.queryByRole("button", { name: "Disconnect: 192.168.1.1" })).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "Disconnect: 192.168.1.5" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("cut_devices", { ids: [1] }));

  act(() => useApp.setState({ cuts: [{ deviceId: 1, victimIp: "192.168.1.5", victimMac: "DC:F8:B9:00:00:05", gatewayIp: "192.168.1.1", gatewayMac: "AA:BB:CC:DD:EE:01", startedAt: 1000, actor: "me" }] }));
  rerender(<Devices />);
  expect(screen.getByText("Cut (ARP)")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Reconnect: 192.168.1.5" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("restore_devices", { ids: [1] }));
});

it("shows the certificate before asking for a password", async () => {
  useApp.setState({ routers: [] });
  render(<AccessPage />);
  await userEvent.click(screen.getByRole("button", { name: "Connect router" }));
  expect(screen.queryByLabelText("Password")).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "Continue" }));
  expect(await screen.findByText("AB:CD")).toBeVisible();
  await userEvent.type(screen.getByLabelText("Administrator account"), "admin");
  await userEvent.type(screen.getByLabelText("Password"), "pw");
  await userEvent.click(screen.getByRole("button", { name: "Connect" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("add_router", { router: { kind: "mikrotik", baseUrl: "https://192.168.1.1", username: "admin", password: "pw", site: "default", certSha256: "ABCD" } }));
});
