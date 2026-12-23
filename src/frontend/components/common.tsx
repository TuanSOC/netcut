import { cn } from "cn";
import {
  CircleAlert, CircleHelp, Cpu, Info, Laptop, Monitor, Printer, Router, Server, ShieldAlert, Smartphone, TriangleAlert,
  type LucideIcon,
} from "lucide-react";
import type { ReactNode } from "react";
import { useT } from "@/i18n";
import type { Category, Severity } from "@/types";

export function Panel({ title, action, className, children }: {
  title?: ReactNode; action?: ReactNode; className?: string; children: ReactNode;
}) {
  return (
    <section className={cn("rounded-lg border bg-card", className)}>
      {title && (
        <header className="flex min-h-11 items-center justify-between gap-3 border-b px-4 py-2">
          <h2 className="font-semibold">{title}</h2>
          {action}
        </header>
      )}
      {children}
    </section>
  );
}

export function Empty({ icon: Icon, title, hint, action }: {
  icon: LucideIcon; title: string; hint?: string; action?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center gap-3 px-6 py-14 text-center">
      <Icon className="size-8 text-muted-foreground" strokeWidth={1.5} />
      <div className="space-y-1">
        <p className="font-medium">{title}</p>
        {hint && <p className="max-w-md text-muted-foreground">{hint}</p>}
      </div>
      {action}
    </div>
  );
}

export const CATEGORY_ICON: Record<Category, LucideIcon> = {
  computer: Monitor, laptop: Laptop, smartphone: Smartphone, router: Router,
  printer: Printer, iot: Cpu, server: Server, unknown: CircleHelp,
};

export function StatusDot({ online, label = true }: { online: boolean; label?: boolean }) {
  const { t } = useT();
  const text = t(online ? "status.online" : "status.offline");
  return (
    <span className="inline-flex items-center gap-2 whitespace-nowrap" title={text}>
      <span className={cn("size-2 rounded-full", online ? "bg-online" : "border border-muted-foreground")} />
      <span className={label ? undefined : "sr-only"}>{text}</span>
    </span>
  );
}

const SEVERITY: Record<Severity, { icon: LucideIcon; color: string }> = {
  CRITICAL: { icon: ShieldAlert, color: "text-critical" },
  HIGH: { icon: TriangleAlert, color: "text-serious" },
  MEDIUM: { icon: CircleAlert, color: "text-warn" },
  LOW: { icon: Info, color: "text-info" },
  INFO: { icon: Info, color: "text-muted-foreground" },
};

export function SeverityTag({ severity }: { severity: Severity }) {
  const { t } = useT();
  const { icon: Icon, color } = SEVERITY[severity];
  return (
    <span className={cn("inline-flex items-center gap-1.5 font-medium whitespace-nowrap", color)}>
      <Icon className="size-4 shrink-0" />
      {t(`sev.${severity}`)}
    </span>
  );
}

export function Fields({ rows }: { rows: [string, ReactNode][] }) {
  const { t } = useT();
  return (
    <dl className="grid grid-cols-[minmax(7rem,auto)_1fr] gap-x-6 gap-y-2.5">
      {rows.map(([label, value]) => (
        <div key={label} className="contents">
          <dt className="text-muted-foreground">{label}</dt>
          <dd className="min-w-0 break-words">{value || <span className="text-muted-foreground">{t("common.none")}</span>}</dd>
        </div>
      ))}
    </dl>
  );
}

export const Mono = ({ children }: { children: ReactNode }) => (
  <span className="font-mono text-[0.8125rem] tabular-nums">{children}</span>
);
