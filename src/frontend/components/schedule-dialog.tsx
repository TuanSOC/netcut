import { CalendarClock, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import { Empty } from "@/components/common";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useT, type Key } from "@/i18n";
import { api, on } from "@/services/api";
import { useApp } from "@/stores/app";
import type { Device, NewSchedule, Schedule } from "@/types";

const DAY_KEYS = ["sched.mon", "sched.tue", "sched.wed", "sched.thu", "sched.fri", "sched.sat", "sched.sun"] as const;
const ALL_DAYS = 0b1111111;
const WEEKDAYS = 0b0011111;
const WEEKENDS = 0b1100000;

function fmtTime(min: number) {
  const h = String(Math.floor(min / 60)).padStart(2, "0");
  const m = String(min % 60).padStart(2, "0");
  return `${h}:${m}`;
}

function parseTime(s: string): number {
  const [h, m] = s.split(":").map(Number);
  return (h || 0) * 60 + (m || 0);
}

function DayBadges({ days, t }: { days: number; t: (k: Key) => string }) {
  return (
    <span className="flex gap-0.5 flex-wrap">
      {DAY_KEYS.map((k, i) => (
        <span key={i} className={`text-xs px-1 rounded ${days >> i & 1 ? "bg-primary/20 text-primary" : "bg-muted text-muted-foreground"}`}>
          {t(k)}
        </span>
      ))}
    </span>
  );
}

export function SchedulesList() {
  const { t } = useT();
  const devices = useApp((s) => s.devices);
  const [schedules, setSchedules] = useState<Schedule[]>([]);
  const [adding, setAdding] = useState(false);

  const load = useCallback(() => { api.listSchedules().then(setSchedules).catch(() => {}); }, []);
  useEffect(() => { load(); const u = on("schedules:changed", load); return () => { u.then((f) => f()); }; }, [load]);

  const deviceMap = new Map(devices.map((d) => [d.id, d]));

  async function handleToggle(id: number, enabled: boolean) {
    try { await api.toggleSchedule(id, enabled); } catch { toast.error("Failed"); }
  }

  async function handleDelete(id: number) {
    if (!confirm(t("sched.deleteConfirm"))) return;
    try { await api.deleteSchedule(id); } catch { toast.error("Failed"); }
  }

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <h3 className="font-medium">{t("sched.title")}</h3>
        <Button size="sm" onClick={() => setAdding(true)}>{t("sched.add")}</Button>
      </div>

      {adding && <AddScheduleForm devices={devices} onDone={() => { setAdding(false); }} />}

      {schedules.length === 0 && !adding && (
        <Empty icon={CalendarClock} title={t("sched.empty")} hint={t("sched.emptyHint")} />
      )}

      {schedules.length > 0 && (
        <div className="rounded-md border overflow-auto">
          <table className="w-full text-sm">
            <thead className="bg-muted/50 text-left">
              <tr>
                <th className="px-3 py-2">{t("sched.device")}</th>
                <th className="px-3 py-2">{t("sched.action")}</th>
                <th className="px-3 py-2">{t("sched.days")}</th>
                <th className="px-3 py-2">{t("sched.time")}</th>
                <th className="px-3 py-2">{t("sched.enabled")}</th>
                <th className="px-3 py-2" />
              </tr>
            </thead>
            <tbody>
              {schedules.map((s) => {
                const dev = deviceMap.get(s.deviceId);
                const overnight = s.startMin > s.endMin;
                return (
                  <tr key={s.id} className="border-t">
                    <td className="px-3 py-2">{dev ? (dev.name || dev.hostname || dev.ip) : `#${s.deviceId}`}</td>
                    <td className="px-3 py-2">
                      <Badge variant={s.action === "cut" ? "destructive" : "secondary"}>
                        {s.action === "cut" ? t("sched.cut") : t("sched.block")}
                      </Badge>
                    </td>
                    <td className="px-3 py-2"><DayBadges days={s.cronDays} t={t} /></td>
                    <td className="px-3 py-2 font-mono text-xs">
                      {fmtTime(s.startMin)} – {fmtTime(s.endMin)}
                      {overnight && <span className="ml-1 text-muted-foreground">({t("sched.overnight")})</span>}
                    </td>
                    <td className="px-3 py-2">
                      <input type="checkbox" checked={s.enabled} onChange={(e) => handleToggle(s.id, e.target.checked)} />
                    </td>
                    <td className="px-3 py-2">
                      <Button variant="ghost" size="icon" onClick={() => handleDelete(s.id)}>
                        <Trash2 className="h-4 w-4" />
                      </Button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function AddScheduleForm({ devices, onDone }: { devices: Device[]; onDone: () => void }) {
  const { t } = useT();
  const [deviceId, setDeviceId] = useState<number>(devices[0]?.id ?? 0);
  const [action, setAction] = useState<"cut" | "block">("cut");
  const [cronDays, setCronDays] = useState(ALL_DAYS);
  const [startTime, setStartTime] = useState("22:00");
  const [endTime, setEndTime] = useState("06:00");
  const [saving, setSaving] = useState(false);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    try {
      const schedule: NewSchedule = {
        deviceId,
        action,
        cronDays,
        startMin: parseTime(startTime),
        endMin: parseTime(endTime),
      };
      await api.addSchedule(schedule);
      onDone();
    } catch (err) {
      toast.error(String(err));
    } finally {
      setSaving(false);
    }
  }

  const eligible = devices.filter((d) => !d.isGateway && !d.isLocal);

  return (
    <form onSubmit={handleSubmit} className="border rounded-md p-4 space-y-3 bg-muted/30">
      <div className="grid grid-cols-2 gap-3">
        <label className="space-y-1">
          <span className="text-xs font-medium">{t("sched.device")}</span>
          <select className="w-full rounded border px-2 py-1.5 text-sm bg-background" value={deviceId} onChange={(e) => setDeviceId(Number(e.target.value))}>
            {eligible.map((d) => <option key={d.id} value={d.id}>{d.name || d.hostname || d.ip}</option>)}
          </select>
        </label>
        <label className="space-y-1">
          <span className="text-xs font-medium">{t("sched.action")}</span>
          <select className="w-full rounded border px-2 py-1.5 text-sm bg-background" value={action} onChange={(e) => setAction(e.target.value as "cut" | "block")}>
            <option value="cut">{t("sched.cut")}</option>
            <option value="block">{t("sched.block")}</option>
          </select>
        </label>
      </div>

      <div className="space-y-1">
        <span className="text-xs font-medium">{t("sched.days")}</span>
        <div className="flex gap-1 flex-wrap">
          {DAY_KEYS.map((k, i) => (
            <button key={i} type="button"
              className={`text-xs px-2 py-1 rounded border ${cronDays >> i & 1 ? "bg-primary text-primary-foreground" : "bg-background"}`}
              onClick={() => setCronDays((d) => d ^ (1 << i))}
            >{t(k)}</button>
          ))}
          <span className="text-muted-foreground">|</span>
          <button type="button" className="text-xs px-2 py-1 rounded border bg-background" onClick={() => setCronDays(ALL_DAYS)}>{t("sched.everyDay")}</button>
          <button type="button" className="text-xs px-2 py-1 rounded border bg-background" onClick={() => setCronDays(WEEKDAYS)}>{t("sched.weekdays")}</button>
          <button type="button" className="text-xs px-2 py-1 rounded border bg-background" onClick={() => setCronDays(WEEKENDS)}>{t("sched.weekends")}</button>
        </div>
      </div>

      <div className="grid grid-cols-2 gap-3">
        <label className="space-y-1">
          <span className="text-xs font-medium">{t("acc.from")}</span>
          <input type="time" className="w-full rounded border px-2 py-1.5 text-sm bg-background" value={startTime} onChange={(e) => setStartTime(e.target.value)} />
        </label>
        <label className="space-y-1">
          <span className="text-xs font-medium">{t("acc.to")}</span>
          <input type="time" className="w-full rounded border px-2 py-1.5 text-sm bg-background" value={endTime} onChange={(e) => setEndTime(e.target.value)} />
        </label>
      </div>

      <div className="flex gap-2 justify-end">
        <Button type="button" variant="ghost" size="sm" onClick={onDone}>{t("common.cancel")}</Button>
        <Button type="submit" size="sm" disabled={saving || cronDays === 0 || eligible.length === 0}>{t("common.save")}</Button>
      </div>
    </form>
  );
}
