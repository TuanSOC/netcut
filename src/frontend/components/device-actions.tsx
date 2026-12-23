import { Ellipsis, Router as RouterIcon, Wifi, WifiOff } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { AccessDialog, BLOCKED, canControl, OPEN } from "@/components/access-dialog";
import { useAction } from "@/hooks/use-action";
import { useT } from "@/i18n";
import { deviceName } from "@/lib/format";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import type { Device, DeviceUpdate, Trust } from "@/types";

export const toUpdate = (d: Device): DeviceUpdate => ({
  name: d.name, description: d.description, category: d.category, trust: d.trust, groupName: d.groupName, owner: d.owner, tags: d.tags,
});

export function DeviceActions({ device: d }: { device: Device }) {
  const { t } = useT();
  const { select, refreshDevices, openRouterConnect } = useApp.getState();
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const [access, setAccess] = useState(false);
  const [needRouter, setNeedRouter] = useState(false);
  const policy = useApp((s) => s.access.find((a) => a.deviceId === d.id));
  const routers = useApp((s) => s.routers);
  const eligible = !d.isGateway && !d.isLocal && !!d.mac;
  const controllable = canControl(d, routers);
  const isBlocked = !!policy && policy.mode !== "open";
  const setTrust = (trust: Trust) => run(async () => {
    await api.updateDevice(d.id, { ...toUpdate(d), trust });
    await refreshDevices();
  });
  const toggleAccess = () => {
    if (!controllable) {
      setNeedRouter(true);
      return;
    }
    void run(async () => {
      await api.setAccess([d.id], isBlocked ? OPEN : BLOCKED, "");
      toast(t("acc.sent"));
    });
  };
  return (
    <div className="flex items-center gap-1">
      {eligible && (
        <Button
          size="sm"
          variant={isBlocked ? "outline" : "destructive"}
          className="h-7 px-2 text-xs"
          disabled={busy}
          aria-label={`${t(isBlocked ? "acc.reconnect" : "acc.disconnect")}: ${d.ip}`}
          onClick={toggleAccess}
        >
          {isBlocked ? <Wifi className="size-3.5" /> : <WifiOff className="size-3.5" />}
          {t(isBlocked ? "acc.reconnect" : "acc.disconnect")}
        </Button>
      )}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="ghost" size="icon" className="size-8" disabled={busy} aria-label={`${t("dev.actions")}: ${d.ip}`}><Ellipsis /></Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => select(d.id)}>{t("dev.open")}</DropdownMenuItem>
          <DropdownMenuSeparator />
          {d.trust !== "trusted" && <DropdownMenuItem onSelect={() => setTrust("trusted")}>{t("dev.trust")}</DropdownMenuItem>}
          {d.trust !== "flagged" && <DropdownMenuItem onSelect={() => setTrust("flagged")}>{t("dev.flag")}</DropdownMenuItem>}
          {d.trust !== "unknown" && <DropdownMenuItem onSelect={() => setTrust("unknown")}>{t("dev.unverify")}</DropdownMenuItem>}
          {eligible && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => (controllable ? setAccess(true) : setNeedRouter(true))}>{t(policy ? "acc.change" : "acc.block")}</DropdownMenuItem>
              {controllable && isBlocked && <DropdownMenuItem onSelect={() => run(() => api.setAccess([d.id], OPEN, ""))}>{t("acc.unblock")}</DropdownMenuItem>}
            </>
          )}
          <DropdownMenuSeparator />
          <DropdownMenuItem variant="destructive" onSelect={() => setAsking(true)}>{t("dev.delete")}</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <AccessDialog devices={access ? [d] : []} onClose={() => setAccess(false)} />
      <Dialog open={needRouter} onOpenChange={setNeedRouter}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("acc.noRouter")}</DialogTitle>
            <DialogDescription>{t("acc.noRouterHint")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setNeedRouter(false)}>{t("common.cancel")}</Button>
            <Button onClick={() => { setNeedRouter(false); openRouterConnect(); }}>
              <RouterIcon className="size-4" />{t("acc.connect")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
      <Dialog open={asking} onOpenChange={setAsking}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("dev.deleteAsk", { name: deviceName(d) ?? d.ip })}</DialogTitle>
            <DialogDescription>{t("dev.deleteText")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setAsking(false)}>{t("common.cancel")}</Button>
            <Button
              variant="destructive" disabled={busy}
              onClick={async () => {
                const ok = await run(async () => { await api.deleteDevice(d.id); await refreshDevices(); });
                if (ok) { setAsking(false); select(null); toast.success(t("dev.deleted")); }
              }}
            >{t("dev.delete")}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
