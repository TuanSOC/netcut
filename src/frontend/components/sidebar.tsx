import { cn } from "cn";
import { Activity, History, LayoutDashboard, MonitorSmartphone, Network, Radar, Settings, ShieldAlert, ShieldBan, type LucideIcon } from "lucide-react";
import { useT } from "@/i18n";
import { PAGES, useApp, type Page } from "@/stores/app";

const ICON: Record<Page, LucideIcon> = {
  overview: LayoutDashboard, devices: MonitorSmartphone, scanner: Radar, topology: Network, access: ShieldBan,
  traffic: Activity, alerts: ShieldAlert, history: History, settings: Settings,
};

export function Sidebar() {
  const { t } = useT();
  const page = useApp((s) => s.page);
  const go = useApp((s) => s.go);
  const unread = useApp((s) => s.alerts.filter((a) => !a.acknowledged && a.severity !== "INFO").length);
  const activeCuts = useApp((s) => s.cuts.length);
  const on = useApp((s) => s.settings?.monitoringEnabled ?? false);
  return (
    <aside className="flex w-56 shrink-0 flex-col border-r bg-sidebar">
      <p className="px-5 py-5 text-base font-semibold tracking-tight">LAN Manager Pro</p>
      <nav className="flex-1 space-y-0.5 px-3">
        {PAGES.map((p) => {
          const Icon = ICON[p];
          return (
            <button
              key={p} type="button" onClick={() => go(p)} aria-current={p === page ? "page" : undefined}
              className={cn("flex w-full items-center gap-3 rounded-md px-3 py-2 text-left text-muted-foreground transition-colors hover:bg-accent hover:text-foreground",
                p === page && "bg-accent font-medium text-foreground")}
            >
              <Icon className="size-4" />{t(`nav.${p}`)}
              {p === "access" && activeCuts > 0 && <span className="ml-auto rounded bg-destructive px-1.5 text-xs font-semibold text-destructive-foreground tabular-nums">{activeCuts}</span>}
              {p === "alerts" && unread > 0 && <span className="ml-auto rounded bg-warn px-1.5 text-xs font-semibold text-background tabular-nums">{unread}</span>}
            </button>
          );
        })}
      </nav>
      <p className="flex items-center gap-2 border-t px-5 py-3 text-xs text-muted-foreground">
        <span className={cn("size-2 rounded-full", on ? "bg-online" : "border border-muted-foreground")} />{t(on ? "monitor.on" : "monitor.off")}
      </p>
    </aside>
  );
}
