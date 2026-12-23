import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { Latency } from "@/components/latency";
import { duration, serviceLabel } from "@/lib/format";
import { useApp } from "@/stores/app";
import { settings } from "./fixtures";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

beforeEach(() => {
  invoke.mockReset();
  useApp.setState({ settings: { ...settings, language: "en" } });
});

it("labels known ports and leaves unknown ones as numbers", () => {
  expect(serviceLabel(9100)).toBe("JetDirect \u00b7 9100");
  expect(serviceLabel(443)).toBe("HTTPS \u00b7 443");
  expect(serviceLabel(12345)).toBe("12345");
});

it("formats a human duration in both languages", () => {
  expect(duration(3 * 3600_000 + 12 * 60_000, "en")).toBe("3 hrs 12 mins");
  expect(duration(26 * 3600_000, "vi")).toBe("1 ngày 2 giờ");
  expect(duration(10_000, "en")).toBe("under a minute");
});

it("draws a latency sparkline once there are two samples", async () => {
  invoke.mockResolvedValue([
    { at: 1, rttMs: 4 },
    { at: 2, rttMs: 9 },
    { at: 3, rttMs: 6 },
  ]);
  render(<Latency deviceId={7} />);
  expect(await screen.findByRole("img", { name: "Recent latency chart" })).toBeInTheDocument();
  expect(screen.getByText("Now 6 ms (low 4, high 9)")).toBeVisible();
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("device_latency", { id: 7 }));
});

it("shows nothing with fewer than two samples", async () => {
  invoke.mockResolvedValue([{ at: 1, rttMs: 4 }]);
  const { container } = render(<Latency deviceId={7} />);
  await waitFor(() => expect(invoke).toHaveBeenCalled());
  expect(container.querySelector("svg")).toBeNull();
});
