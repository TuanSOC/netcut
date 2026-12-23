import { useMemo } from "react";
import { useApp } from "@/stores/app";

/** The adapter in use and the devices that belong to its subnet. */
export function useNetwork() {
  const interfaces = useApp((s) => s.interfaces);
  const activeId = useApp((s) => s.activeId);
  const devices = useApp((s) => s.devices);
  return useMemo(() => {
    const active = interfaces.find((i) => i.id === activeId) ?? null;
    const here = active ? devices.filter((d) => d.networkCidr === active.scanCidr) : [];
    return { active, here };
  }, [interfaces, activeId, devices]);
}
