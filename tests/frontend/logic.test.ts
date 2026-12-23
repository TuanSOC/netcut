import { describe, expect, it } from "vitest";
import { mapBlocks } from "@/components/address-map";
import { alertText, errorText, translate, type Key, type T } from "@/i18n";
import { en } from "@/i18n/en";
import { vi as viDict } from "@/i18n/vi";
import { bitrate, bytes, intToIp, ipToInt, relative } from "@/lib/format";
import { filterDevices, NO_FILTERS } from "@/pages/devices";
import { layers } from "@/pages/topology";
import { toAppError } from "@/services/api";
import { alert, device } from "./fixtures";

const t: T = (k, p) => translate("en", k, p);

describe("translations", () => {
  it("use the same placeholders in both languages", () => {
    const holes = (s: string) => [...s.matchAll(/\{\w+\}/g)].map(String).sort();
    for (const k of Object.keys(viDict) as Key[]) expect(holes(en[k]), k).toEqual(holes(viDict[k]));
  });
  it("describe alerts from evidence and tolerate unknown kinds", () => {
    expect(alertText(t, alert()).detail).toContain("192.168.1.7");
    expect(alertText(t, alert({ kind: "interface_changed", evidence: { interface: "Wi-Fi", change: "disconnected" } })).detail).toBe("Wi-Fi: disconnected.");
    expect(alertText(t, alert({ kind: "new_device", evidence: { ip: "10.0.0.2", mac: "AA", vendor: null } })).detail).toBe("10.0.0.2, MAC AA, vendor unknown.");
    expect(alertText(t, alert({ kind: "future" })).title).toBe("future");
  });
  it("explain errors", () => {
    expect(errorText(t, { code: "range_too_large", message: "" })).toContain("/20");
    expect(errorText(t, toAppError(new Error("boom")))).toContain("boom");
  });
});

describe("formatting", () => {
  it("units, time and addresses", () => {
    expect([bitrate(0), bitrate(1_500_000), bytes(1536)]).toEqual(["0 bps", "1.5 Mbps", "1.5 KB"]);
    expect(relative(0, "en", 7_200_000)).toBe("2 hours ago");
    expect(relative(5000, "en", 0)).toBe("now");
    expect(intToIp(ipToInt("192.168.1.254"))).toBe("192.168.1.254");
  });
});

describe("devices", () => {
  const list = [device(), device({ id: 2, ip: "192.168.1.6", hostname: "tv", vendor: "Sony", online: false, tags: ["phòng khách"], category: "iot" })];
  const ids = (p: object) => filterDevices(list, { ...NO_FILTERS, ...p }).map((d) => d.id);
  it("filter by text and facets together", () => {
    expect(ids({})).toEqual([1, 2]);
    expect(ids({ text: "SONY khách" })).toEqual([2]);
    expect(ids({ text: "dc-f8-b9-00-00-05", status: "online" })).toEqual([1, 2].slice(0, 1));
    expect(ids({ status: "offline", category: "printer" })).toEqual([]);
  });
  it("topology separates by evidence", () => {
    const l = layers([device({ isGateway: true }), device({ id: 2 }), device({ id: 3, mac: null })]);
    expect([l.gateway?.id, l.segment.map((d) => d.id), l.routed.map((d) => d.id), l.local]).toEqual([1, [2], [3], undefined]);
  });
  it("address map draws only used blocks of large ranges", () => {
    expect(mapBlocks("192.168.1.0/24", [])).toHaveLength(1);
    expect(mapBlocks("10.0.0.0/20", [device({ ip: "10.0.3.9" })])).toEqual([{ base: ipToInt("10.0.3.0"), size: 256 }]);
  });
});
