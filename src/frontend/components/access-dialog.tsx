import { cn } from "cn";
import { Ban, CircleCheck, Clock, TriangleAlert } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Field } from "@/components/device-sheet";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useAction } from "@/hooks/use-action";
import { useT, type Lang, type T } from "@/i18n";
import { dateTime, deviceName } from "@/lib/format";
import { api } from "@/services/api";
import type { Access, Device, Policy, RouterInfo } from "@/types";

export const OPEN: Policy = { mode: "open", until: null, days: 127, startMin: 0, endMin: 0 };
export const BLOCKED: Policy = { mode: "blocked", until: null, days: 127, startMin: 0, endMin: 0 };
const HOWS = ["blocked", "temporary", "allowed_until", "scheduled"] as const;
type How = (typeof HOWS)[number];

/** Same rule as the backend, which has the final say. */
export const canControl = (d: Device, routers: RouterInfo[]) =>
  !d.isGateway && !d.isLocal && !!d.mac && routers.some((r) => r.networkCidr === d.networkCidr);

export const clock = (min: number) => `${String(Math.floor(min / 60)).padStart(2, "0")}:${String(min % 60).padStart(2, "0")}`;
export const minutes = (s: string) => { const [h, m] = s.split(":").map(Number); return h * 60 + m; };

/** Short weekday names, Monday first. 2024-01-01 was a Monday. */
export const weekdays = (lang: Lang) =>
  Array.from({ length: 7 }, (_, i) => new Intl.DateTimeFormat(lang, { weekday: "short" }).format(new Date(2024, 0, 1 + i)));

export function policyText(t: T, lang: Lang, p: Policy): string {
  if (p.mode === "scheduled") {
    const days = weekdays(lang).filter((_, i) => (p.days >> i) & 1).join(", ");
    return p.startMin === p.endMin ? t("acc.p.allDay", { days }) : t("acc.p.scheduled", { days, from: clock(p.startMin), to: clock(p.endMin) });
  }
  const time = p.until === null ? "" : dateTime(p.until, lang);
  return p.mode === "blocked" && p.until !== null ? t("acc.p.temporary", { time }) : t(`acc.p.${p.mode}`, { time });
}

export function AccessState({ access: a }: { access: Access }) {
  const { t } = useT();
  const [Icon, color, text] = a.state === "failed" ? [TriangleAlert, "text-serious", t("acc.state.failed")] as const
    : a.state === "pending" ? [Clock, "text-warn", t("acc.state.pending")] as const
    : a.blocked ? [Ban, "text-critical", t("acc.state.blocked")] as const
    : [CircleCheck, "text-online", t("acc.state.allowed")] as const;
  return <span className={cn("inline-flex items-center gap-1 text-xs font-medium whitespace-nowrap", color)} title={a.error ?? undefined}><Icon className="size-3.5" />{text}</span>;
}

/** Open while `devices` is not empty. */
export function AccessDialog({ devices, onClose }: { devices: Device[]; onClose: () => void }) {
  return (
    <Dialog open={devices.length > 0} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>{devices.length > 0 && <Form devices={devices} onClose={onClose} />}</DialogContent>
    </Dialog>
  );
}

function Form({ devices, onClose }: { devices: Device[]; onClose: () => void }) {
  const { t, lang } = useT();
  const { busy, run } = useAction();
  const [how, setHow] = useState<How>("blocked");
  const [hours, setHours] = useState("1");
  const [from, setFrom] = useState("22:00");
  const [to, setTo] = useState("06:00");
  const [days, setDays] = useState(127);
  const [reason, setReason] = useState("");
  const timed = how === "temporary" || how === "allowed_until";
  const h = Number(hours);
  const valid = timed ? h > 0 && h <= 8760 : how !== "scheduled" || (days > 0 && !!from && !!to);
  const random = devices.filter((d) => d.macRandomized).length;
  const submit = async () => {
    const policy: Policy = {
      mode: how === "temporary" ? "blocked" : how, until: timed ? Date.now() + Math.round(h * 3_600_000) : null,
      days: how === "scheduled" ? days : 127,
      startMin: how === "scheduled" ? minutes(from) : 0, endMin: how === "scheduled" ? minutes(to) : 0,
    };
    if (await run(() => api.setAccess(devices.map((d) => d.id), policy, reason))) { toast(t("acc.sent")); onClose(); }
  };
  const [first] = devices;
  return (
    <form className="space-y-4" onSubmit={(e) => { e.preventDefault(); void submit(); }}>
      <DialogHeader>
        <DialogTitle>{devices.length === 1 ? t("acc.titleOne", { name: deviceName(first) ?? first.ip }) : t("acc.title", { count: devices.length })}</DialogTitle>
        <DialogDescription>{t("acc.about")}</DialogDescription>
      </DialogHeader>
      <Field id="a-how" label={t("acc.how")}>
        <Select value={how} onValueChange={(v) => setHow(v as How)}>
          <SelectTrigger id="a-how" className="w-full"><SelectValue /></SelectTrigger>
          <SelectContent>{HOWS.map((x) => <SelectItem key={x} value={x}>{t(`acc.how.${x}`)}</SelectItem>)}</SelectContent>
        </Select>
      </Field>
      {timed && <Field id="a-hours" label={t("acc.hours")}><Input id="a-hours" type="number" min="0.25" max="8760" step="0.25" value={hours} onChange={(e) => setHours(e.target.value)} /></Field>}
      {how === "scheduled" && (
        <>
          <div className="grid grid-cols-2 gap-3">
            <Field id="a-from" label={t("acc.from")}><Input id="a-from" type="time" value={from} onChange={(e) => setFrom(e.target.value)} /></Field>
            <Field id="a-to" label={t("acc.to")}><Input id="a-to" type="time" value={to} onChange={(e) => setTo(e.target.value)} /></Field>
          </div>
          <p className="text-xs text-muted-foreground">{t("acc.windowHint")}</p>
          <div role="group" aria-label={t("acc.days")} className="flex gap-1">
            {weekdays(lang).map((d, i) => (
              <Button key={d} type="button" size="sm" className="flex-1 px-0" aria-pressed={!!((days >> i) & 1)} variant={(days >> i) & 1 ? "default" : "outline"} onClick={() => setDays(days ^ (1 << i))}>{d}</Button>
            ))}
          </div>
        </>
      )}
      <Field id="a-reason" label={t("acc.reason")}><Input id="a-reason" maxLength={300} value={reason} onChange={(e) => setReason(e.target.value)} /></Field>
      {random > 0 && <p className="text-warn">{t("acc.randomWarn", { count: random })}</p>}
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onClose}>{t("common.cancel")}</Button>
        <Button type="submit" disabled={busy || !valid}>{t("acc.apply")}</Button>
      </DialogFooter>
    </form>
  );
}
