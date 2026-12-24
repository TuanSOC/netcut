import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Mono, Panel } from "@/components/common";
import { Field } from "@/components/device-sheet";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { useAction } from "@/hooks/use-action";
import { useT, type Key } from "@/i18n";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import type { AppInfo, Settings } from "@/types";

type Num = "pollIntervalSecs" | "offlineAfterMisses" | "fullScanIntervalMins" | "scanConcurrency" | "scanRatePerSec" | "scanTimeoutMs" | "scanRetries" | "retentionDays";
// Same limits as Settings::validate in the backend, which has the final say.
const NUMBERS: Record<Num, [Key, number, number]> = {
  pollIntervalSecs: ["set.poll", 10, 3600], offlineAfterMisses: ["set.misses", 1, 20], fullScanIntervalMins: ["set.full", 0, 1440],
  scanConcurrency: ["set.concurrency", 1, 200], scanRatePerSec: ["set.rate", 10, 500], scanTimeoutMs: ["set.timeout", 200, 5000], scanRetries: ["set.retries", 0, 3],
  retentionDays: ["set.retention", 1, 3650],
};
const KEYS = Object.keys(NUMBERS) as Num[];
const pick = (s: Settings) => Object.fromEntries(KEYS.map((k) => [k, String(s[k])])) as Record<Num, string>;

export default function SettingsPage() {
  const { t } = useT();
  const settings = useApp((s) => s.settings);
  const pcap = useApp((s) => s.pcap);
  const nmap = useApp((s) => s.nmap);
  const save = useApp((s) => s.saveSettings);
  const { busy, run } = useAction();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [draft, setDraft] = useState(() => (settings ? pick(settings) : null));
  useEffect(() => { void run(async () => setInfo(await api.appInfo())); }, [run]);
  if (!settings || !draft) return null;
  const valid = (k: Num) => { const n = Number(draft[k]); return draft[k] !== "" && Number.isInteger(n) && n >= NUMBERS[k][1] && n <= NUMBERS[k][2]; };
  const dirty = KEYS.some((k) => draft[k] !== String(settings[k]));
  const num = (k: Num) => {
    const [label, min, max] = NUMBERS[k];
    return (
      <Field key={k} id={k} label={t(label)} hint={t("set.range", { min, max })}>
        <Input id={k} type="number" min={min} max={max} aria-invalid={!valid(k)} value={draft[k]} onChange={(e) => setDraft({ ...draft, [k]: e.target.value })} />
      </Field>
    );
  };
  return (
    <form className="max-w-4xl space-y-4" noValidate onSubmit={async (e) => {
      e.preventDefault();
      if (await run(() => save(Object.fromEntries(KEYS.map((k) => [k, Number(draft[k])]))))) toast.success(t("common.saved"));
    }}>
      <Panel title={t("set.general")}>
        <div className="grid grid-cols-2 gap-4 p-4">
          <Field id="lang" label={t("set.language")}>
            <Select value={settings.language} onValueChange={(v) => run(() => save({ language: v as Settings["language"] }))}>
              <SelectTrigger id="lang" className="w-full"><SelectValue /></SelectTrigger>
              <SelectContent><SelectItem value="vi">Tiếng Việt</SelectItem><SelectItem value="en">English</SelectItem></SelectContent>
            </Select>
          </Field>
          <Field id="theme" label={t("set.theme")}>
            <Select value={settings.theme} onValueChange={(v) => run(() => save({ theme: v as Settings["theme"] }))}>
              <SelectTrigger id="theme" className="w-full"><SelectValue /></SelectTrigger>
              <SelectContent><SelectItem value="dark">{t("set.dark")}</SelectItem><SelectItem value="light">{t("set.light")}</SelectItem></SelectContent>
            </Select>
          </Field>
        </div>
        <div className="flex items-center justify-between gap-4 p-4 border-t">
          <div><Label htmlFor="tray">{t("set.minimizeToTray")}</Label><p className="text-xs text-muted-foreground">{t("set.minimizeToTrayDesc")}</p></div>
          <Switch id="tray" checked={settings.minimizeToTray} onCheckedChange={(v) => run(() => save({ minimizeToTray: v }))} />
        </div>
      </Panel>
      <Panel title={t("set.monitor")}>
        <div className="space-y-4 p-4">
          <div className="flex items-center justify-between gap-4">
            <div><Label htmlFor="mon">{t("set.monitorEnabled")}</Label><p className="text-xs text-muted-foreground">{t("set.monitorHint")}</p></div>
            <Switch id="mon" checked={settings.monitoringEnabled} onCheckedChange={(v) => run(() => save({ monitoringEnabled: v }))} />
          </div>
          <div className="flex items-center justify-between gap-4">
            <div><Label htmlFor="quar">{t("set.quarantine")}</Label><p className="text-xs text-muted-foreground">{t("set.quarantineHint")}</p></div>
            <Switch id="quar" checked={settings.quarantineNewDevices} onCheckedChange={(v) => run(() => save({ quarantineNewDevices: v }))} />
          </div>
          <div className="grid grid-cols-3 items-end gap-4">{(["pollIntervalSecs", "offlineAfterMisses", "fullScanIntervalMins"] as const).map(num)}</div>
        </div>
      </Panel>
      <Panel title={t("notif.title")}>
        <div className="flex items-center justify-between gap-4 p-4">
          <div><Label htmlFor="notif">{t("notif.title")}</Label><p className="text-xs text-muted-foreground">{t("notif.desc")}</p></div>
          <Switch id="notif" checked={settings.desktopNotifications} onCheckedChange={(v) => run(() => save({ desktopNotifications: v }))} />
        </div>
      </Panel>
      <Panel title={t("webhook.title")}>
        <div className="space-y-3 p-4">
          <div>
            <Label htmlFor="webhook-url">{t("webhook.url")}</Label>
            <p className="text-xs text-muted-foreground">{t("webhook.help")}</p>
          </div>
          <div className="flex gap-2">
            <Input id="webhook-url" placeholder={t("webhook.placeholder")}
              value={settings.webhookUrl ?? ""}
              onChange={(e) => run(() => save({ webhookUrl: e.target.value || null }))} />
            <WebhookTest url={settings.webhookUrl} />
          </div>
        </div>
      </Panel>
      <Panel title={t("set.scan")}>
        <div className="flex items-center justify-between gap-4 px-4 pt-4">
          <div><Label htmlFor="portscan">{t("set.portScan")}</Label><p className="text-xs text-muted-foreground">{t("set.portScanHint")}</p></div>
          <Switch id="portscan" checked={settings.portScanEnabled} onCheckedChange={(v) => run(() => save({ portScanEnabled: v }))} />
        </div>
        <div className="grid grid-cols-4 items-end gap-4 p-4">{(["scanConcurrency", "scanRatePerSec", "scanTimeoutMs", "scanRetries"] as const).map(num)}</div>
      </Panel>
      <Panel title={t("set.data")}>
        <div className="grid grid-cols-[12rem_1fr_auto] items-center gap-6 p-4">
          {num("retentionDays")}
          <div className="min-w-0"><p>{t("set.folder")}</p><p className="break-all text-muted-foreground select-text"><Mono>{info?.dataDir}</Mono></p></div>
          <Button type="button" variant="outline" disabled={busy} onClick={() => run(async () => { const path = await api.exportData("backup"); if (path) toast.success(t("dev.exported", { path })); })}>{t("set.backup")}</Button>
        </div>
      </Panel>
      <Panel title={t("set.about")}>
        <div className="space-y-2 p-4 text-muted-foreground">
          <p>{t("set.aboutText")}{info && ` LAN Manager Pro ${info.version}.`}</p>
          {(pcap || nmap) && (
            <p className="text-xs">
              {pcap && (
                <>
                  {t("cut.npcap")}: {pcap.installed ? t("cut.installed", { version: pcap.version || "Npcap" }) : t("cut.missing")} ·{" "}
                  {t("cut.admin")}: {pcap.elevated ? t("cut.elevated") : t("cut.notElevated")}
                </>
              )}
              {pcap && nmap && " · "}
              {nmap && <>Nmap: {nmap.installed ? (nmap.version || t("cut.ready")) : t("cut.missing")}</>}
            </p>
          )}
        </div>
      </Panel>
      <Button type="submit" disabled={busy || !dirty || !KEYS.every(valid)}>{t("common.save")}</Button>
    </form>
  );
}

function WebhookTest({ url }: { url: string | null }) {
  const { t } = useT();
  const [testing, setTesting] = useState(false);
  if (!url) return null;
  return (
    <Button type="button" variant="outline" size="sm" disabled={testing} onClick={async () => {
      setTesting(true);
      try {
        const code = await api.testWebhook(url);
        toast.success(t("webhook.ok", { code }));
      } catch (e) {
        toast.error(t("webhook.fail", { error: String(e) }));
      } finally {
        setTesting(false);
      }
    }}>
      {testing ? t("webhook.testing") : t("webhook.test")}
    </Button>
  );
}
