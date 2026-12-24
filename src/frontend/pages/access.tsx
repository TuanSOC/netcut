import { RotateCcw, Router as RouterIcon, Scissors, ShieldCheck } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { AccessState, OPEN, policyText } from "@/components/access-dialog";
import { Empty, Fields, Mono, Panel } from "@/components/common";
import { Field } from "@/components/device-sheet";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useAction } from "@/hooks/use-action";
import { useNetwork } from "@/hooks/use-network";
import { useT, type Key } from "@/i18n";
import { dateTime, deviceName } from "@/lib/format";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { SchedulesList } from "@/components/schedule-dialog";
import type { AuditEntry, Policy, RouterInfo, RouterInput, RouterKind } from "@/types";

const KINDS: [RouterKind, string][] = [["mikrotik", "MikroTik"], ["openwrt", "OpenWrt"], ["unifi", "UniFi"]];
const cell = "px-4 py-2";

export default function AccessPage() {
  const { t } = useT();
  const { active } = useNetwork();
  const routers = useApp((s) => s.routers);
  const tab = useApp((s) => s.accessTab);
  const setTab = useApp((s) => s.setAccessTab);
  const router = routers.find((r) => r.networkCidr === active?.scanCidr);
  return (
    <Tabs value={tab} onValueChange={(v) => setTab(v as typeof tab)}>
      <TabsList>
        <TabsTrigger value="policies">{t("acc.tab.policies")}</TabsTrigger>
        <TabsTrigger value="cut">{t("cut.tab")}</TabsTrigger>
        <TabsTrigger value="schedules">{t("sched.tab")}</TabsTrigger>
        <TabsTrigger value="audit">{t("acc.tab.audit")}</TabsTrigger>
        <TabsTrigger value="router">{t("acc.tab.router")}</TabsTrigger>
      </TabsList>
      <TabsContent value="policies" className="pt-2"><Policies router={router} onConnect={() => setTab("router")} /></TabsContent>
      <TabsContent value="cut" className="space-y-4 pt-2"><ArpCuts /></TabsContent>
      <TabsContent value="schedules" className="pt-2"><SchedulesList /></TabsContent>
      <TabsContent value="audit" className="pt-2"><Audit /></TabsContent>
      <TabsContent value="router" className="max-w-2xl space-y-4 pt-2">
        {routers.map((r) => <RouterCard key={r.id} r={r} />)}
        {active && !router && <Connect gateway={active.gateways.find((g) => g.includes("."))} />}
      </TabsContent>
    </Tabs>
  );
}

function Policies({ router, onConnect }: { router?: RouterInfo; onConnect: () => void }) {
  const { t, lang } = useT();
  const { access, devices, select, go } = useApp();
  const { busy, run } = useAction();
  if (access.length === 0) {
    return <Panel>{router
      ? <Empty icon={ShieldCheck} title={t("acc.none")} hint={t("acc.noneHint")} action={<Button onClick={() => go("devices")}>{t("nav.devices")}</Button>} />
      : <Empty icon={RouterIcon} title={t("acc.noRouter")} hint={t("acc.noRouterHint")} action={<Button onClick={onConnect}>{t("acc.connect")}</Button>} />}</Panel>;
  }
  return (
    <Panel><div className="overflow-x-auto"><table className="w-full text-left">
      <thead className="text-xs text-muted-foreground"><tr className="border-b">{(["acc.device", "acc.policy", "acc.status", "acc.reason", "acc.by", "dev.actions"] as const).map((k) => <th key={k} className={`${cell} font-medium`}>{t(k)}</th>)}</tr></thead>
      <tbody>{access.map((a) => {
        const d = devices.find((x) => x.id === a.deviceId);
        return (
          <tr key={a.deviceId} className="border-b last:border-0">
            <td className={cell}><button type="button" className="text-left hover:underline" onClick={() => select(a.deviceId)}>{d ? deviceName(d) ?? d.vendor ?? t("dev.unnamed") : a.deviceId} <Mono>{d?.ip}</Mono></button></td>
            <td className={cell}>{policyText(t, lang, a)}</td>
            <td className={cell}><AccessState access={a} />{a.error && <p className="max-w-72 text-xs break-words text-muted-foreground">{a.error}</p>}</td>
            <td className={cell}>{a.reason}</td>
            <td className={cell}>{a.actor}</td>
            <td className={cell}>{a.mode !== "open" && <Button size="sm" variant="outline" disabled={busy} onClick={() => run(() => api.setAccess([a.deviceId], OPEN, ""))}>{t("acc.unblock")}</Button>}</td>
          </tr>
        );
      })}</tbody>
    </table></div></Panel>
  );
}

function ArpCuts() {
  const { t, lang } = useT();
  const { cuts, pcap, devices, select, go } = useApp();
  const { busy, run } = useAction();
  const ready = !!pcap?.installed && !!pcap?.elevated;
  return (
    <>
      <Panel title={t("cut.status")} action={ready ? <Badge variant="secondary">{t("cut.ready")}</Badge> : undefined}>
        <div className="space-y-3 p-4">
          <p className="text-muted-foreground">{t("cut.about")}</p>
          <Fields rows={[
            [t("cut.npcap"), pcap?.installed
              ? <span className="text-online">{t("cut.installed", { version: pcap.version || "Npcap" })}</span>
              : <span className="text-serious">{t("cut.missing")}</span>],
            [t("cut.admin"), pcap?.elevated
              ? <span className="text-online">{t("cut.elevated")}</span>
              : <span className="text-serious">{t("cut.notElevated")}</span>],
          ]} />
          {!ready && <p className="text-xs text-muted-foreground">{t("cut.needSetup")}</p>}
        </div>
      </Panel>
      <Panel
        title={t("cut.tab")}
        action={cuts.length > 0 && (
          <Button size="sm" variant="outline" disabled={busy} onClick={() => run(async () => { await api.restoreAllCuts(); toast.success(t("cut.restored")); })}>
            <RotateCcw className="size-3.5" />{t("cut.restoreAll")}
          </Button>
        )}
      >
        {cuts.length === 0 ? (
          <Empty icon={Scissors} title={t("cut.none")} hint={t("cut.noneHint")} action={<Button onClick={() => go("devices")}>{t("nav.devices")}</Button>} />
        ) : (
          <div className="overflow-x-auto"><table className="w-full text-left">
            <thead className="text-xs text-muted-foreground"><tr className="border-b">
              {(["acc.device", "dev.mac", "iface.gateway", "cut.since", "acc.by", "dev.actions"] as const).map((k) => <th key={k} className={`${cell} font-medium`}>{t(k)}</th>)}
            </tr></thead>
            <tbody>{cuts.map((c) => {
              const d = devices.find((x) => x.id === c.deviceId);
              return (
                <tr key={c.deviceId} className="border-b last:border-0">
                  <td className={cell}><button type="button" className="text-left hover:underline" onClick={() => select(c.deviceId)}>{d ? deviceName(d) ?? d.vendor ?? t("dev.unnamed") : c.deviceId} <Mono>{c.victimIp}</Mono></button></td>
                  <td className={cell}><Mono>{c.victimMac}</Mono></td>
                  <td className={cell}><Mono>{c.gatewayIp}</Mono></td>
                  <td className={`${cell} whitespace-nowrap`}>{dateTime(c.startedAt, lang)}</td>
                  <td className={cell}>{c.actor}</td>
                  <td className={cell}>
                    <Button size="sm" variant="outline" disabled={busy} onClick={() => run(async () => { await api.restoreDevices([c.deviceId]); toast.success(t("cut.restored")); })}>
                      <RotateCcw className="size-3.5" />{t("cut.restore")}
                    </Button>
                  </td>
                </tr>
              );
            })}</tbody>
          </table></div>
        )}
      </Panel>
    </>
  );
}

function Audit() {
  const { t, lang } = useT();
  const access = useApp((s) => s.access);
  const { busy, run } = useAction();
  const [log, setLog] = useState<AuditEntry[] | null>(null);
  // Access changes come with new results in the log.
  useEffect(() => { void run(async () => setLog(await api.listAudit())); }, [run, access]);
  if (!log) return <Skeleton className="h-40 w-full" />;
  if (log.length === 0) return <Panel><p className="p-4 text-muted-foreground">{t("acc.noAudit")}</p></Panel>;
  const newest = new Map<number, number>();
  for (const e of log) if (e.deviceId !== null && !newest.has(e.deviceId)) newest.set(e.deviceId, e.id);
  return (
    <Panel><div className="overflow-x-auto"><table className="w-full text-left">
      <thead className="text-xs text-muted-foreground"><tr className="border-b">{(["acc.when", "acc.by", "acc.action", "acc.device", "acc.policy", "acc.reason", "acc.result", "dev.actions"] as const).map((k) => <th key={k} className={`${cell} font-medium`}>{t(k)}</th>)}</tr></thead>
      <tbody>{log.map((e) => (
        <tr key={e.id} className="border-b last:border-0">
          <td className={`${cell} whitespace-nowrap`}>{dateTime(e.at, lang)}</td>
          <td className={cell}>{e.actor}</td>
          <td className={cell}>{t(`act.${e.action}` as Key)}</td>
          <td className={cell}>{e.target}</td>
          <td className={cell}>{e.policyAfter && policyText(t, lang, JSON.parse(e.policyAfter) as Policy)}</td>
          <td className={cell}>{e.reason}</td>
          <td className={cell} title={e.error ?? undefined}>{t(`res.${e.result}`)}</td>
          <td className={cell}>{e.undone ? <span className="text-muted-foreground">{t("acc.undone")}</span>
            : e.deviceId !== null && newest.get(e.deviceId) === e.id && !e.action.startsWith("auto_") &&
              <Button size="sm" variant="ghost" disabled={busy} onClick={() => run(async () => { await api.undoAccess(e.id); setLog(await api.listAudit()); })}>{t("acc.undo")}</Button>}</td>
        </tr>
      ))}</tbody>
    </table></div></Panel>
  );
}

function RouterCard({ r }: { r: RouterInfo }) {
  const { t, lang } = useT();
  const { busy, run } = useAction();
  return (
    <Panel title={KINDS.find(([k]) => k === r.kind)?.[1]} action={
      <Button size="sm" variant="outline" disabled={busy} onClick={() => run(async () => { await api.removeRouter(r.id); await useApp.getState().refreshAccess(); })}>{t("rt.remove")}</Button>}>
      <div className="p-4"><Fields rows={[
        [t("rt.identity"), r.identity], [t("dev.network"), <Mono>{r.networkCidr}</Mono>], [t("rt.url"), <Mono>{r.baseUrl}</Mono>], [t("rt.user"), r.username],
        [t("rt.lastOk"), r.lastOkAt && dateTime(r.lastOkAt, lang)], [t("rt.error"), r.lastError && <span className="text-serious">{r.lastError}</span>],
      ]} /></div>
    </Panel>
  );
}

function Connect({ gateway }: { gateway?: string }) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [form, setForm] = useState<RouterInput>({ kind: "mikrotik", baseUrl: gateway ? `https://${gateway}` : "", username: "", password: "", site: "default", certSha256: null });
  const [probed, setProbed] = useState(false);
  const put = (p: Partial<RouterInput>) => setForm((f) => ({ ...f, ...p }));
  // The certificate is approved before any password is typed.
  const probe = () => run(async () => { put(await api.probeRouter(form.baseUrl)); setProbed(true); });
  const save = () => run(async () => { await api.addRouter(form); await useApp.getState().refreshAccess(); toast.success(t("rt.connected")); });
  return (
    <Panel title={t("acc.connect")}>
      <form className="space-y-4 p-4" onSubmit={(e) => { e.preventDefault(); void (probed ? save() : probe()); }}>
        <p className="text-muted-foreground">{t("acc.noRouterHint")}</p>
        <div className="grid grid-cols-2 gap-4">
          <Field id="r-kind" label={t("rt.kind")}>
            <Select value={form.kind} onValueChange={(v) => put({ kind: v as RouterKind })}>
              <SelectTrigger id="r-kind" className="w-full"><SelectValue /></SelectTrigger>
              <SelectContent>{KINDS.map(([k, n]) => <SelectItem key={k} value={k}>{n}</SelectItem>)}</SelectContent>
            </Select>
          </Field>
          <Field id="r-url" label={t("rt.url")} hint={t("rt.urlHint")}>
            <Input id="r-url" className="font-mono" disabled={probed} spellCheck={false} value={form.baseUrl} onChange={(e) => put({ baseUrl: e.target.value })} />
          </Field>
        </div>
        {probed && (
          <>
            {form.certSha256
              ? <div className="space-y-1"><p className="font-medium">{t("rt.cert")}</p><p className="font-mono text-xs break-all select-text">{form.certSha256.match(/../g)?.join(":")}</p><p className="text-xs text-muted-foreground">{t("rt.certHint")}</p></div>
              : <p className="text-warn">{t("rt.plain")}</p>}
            <div className="grid grid-cols-2 gap-4">
              <Field id="r-user" label={t("rt.user")}><Input id="r-user" autoComplete="off" maxLength={128} value={form.username} onChange={(e) => put({ username: e.target.value })} /></Field>
              <Field id="r-pass" label={t("rt.pass")} hint={t("rt.passHint")}><Input id="r-pass" type="password" autoComplete="off" maxLength={256} value={form.password} onChange={(e) => put({ password: e.target.value })} /></Field>
              {form.kind === "unifi" && <Field id="r-site" label={t("rt.site")}><Input id="r-site" value={form.site} onChange={(e) => put({ site: e.target.value })} /></Field>}
            </div>
          </>
        )}
        <div className="flex gap-2">
          <Button type="submit" disabled={busy || (probed ? !form.username : !form.baseUrl)}>{t(probed ? "rt.save" : "rt.next")}</Button>
          {probed && <Button type="button" variant="ghost" onClick={() => { setProbed(false); put({ certSha256: null, password: "" }); }}>{t("rt.back")}</Button>}
        </div>
      </form>
    </Panel>
  );
}
