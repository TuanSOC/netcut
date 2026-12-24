import { Loader2, Power, Radar, Router as RouterIcon, Wifi, WifiOff } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { AccessDialog, AccessState, BLOCKED, canControl, OPEN, policyText } from "@/components/access-dialog";
import { Fields, Mono, StatusDot } from "@/components/common";
import { Latency } from "@/components/latency";
import { toUpdate } from "@/components/device-actions";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { useAction } from "@/hooks/use-action";
import { errorText, useT, type Key } from "@/i18n";
import { categoryColor, domainToApp } from "@/lib/domain-apps";
import { dateTime, deviceName, duration, relative, serviceLabel } from "@/lib/format";
import { api, toAppError } from "@/services/api";
import { useApp } from "@/stores/app";
import { CATEGORIES, TRUST, type AppError, type Category, type Device, type DeviceEvent, type DnsQuery, type NmapProfile, type Trust } from "@/types";

export function DeviceSheet() {
  const { t } = useT();
  const id = useApp((s) => s.selectedDevice);
  const device = useApp((s) => s.devices.find((d) => d.id === s.selectedDevice));
  const select = useApp((s) => s.select);
  return (
    <Sheet open={!!device} onOpenChange={(open) => !open && select(null)}>
      <SheetContent className="w-[32rem] gap-0 overflow-y-auto sm:max-w-[32rem]">
        {device && (
          <>
            <SheetHeader className="border-b">
              <SheetTitle className="pr-8 text-lg">{deviceName(device) ?? device.vendor ?? t("dev.unnamed")}</SheetTitle>
              <SheetDescription asChild>
                <div className="flex flex-wrap items-center gap-3"><StatusDot online={device.online} /><Mono>{device.ip}</Mono>
                  {device.isGateway && <Badge variant="secondary">{t("dev.gateway")}</Badge>}
                  {device.isLocal && <Badge variant="secondary">{t("dev.this")}</Badge>}
                </div>
              </SheetDescription>
            </SheetHeader>
            <Tabs defaultValue="info" className="p-4" key={id}>
              <TabsList className="w-full">
                <TabsTrigger value="info">{t("dev.info")}</TabsTrigger>
                <TabsTrigger value="activity">{t("dev.activity")}</TabsTrigger>
                <TabsTrigger value="nmap">{t("nmap.tab")}</TabsTrigger>
                <TabsTrigger value="edit">{t("dev.edit")}</TabsTrigger>
                <TabsTrigger value="history">{t("dev.history")}</TabsTrigger>
              </TabsList>
              <TabsContent value="info" className="pt-3"><Details d={device} /></TabsContent>
              <TabsContent value="activity" className="pt-3"><DnsActivity d={device} /></TabsContent>
              <TabsContent value="nmap" className="pt-3 space-y-6"><NmapPanel d={device} /><EnrichPanel d={device} /></TabsContent>
              <TabsContent value="edit" className="pt-3"><EditForm d={device} /></TabsContent>
              <TabsContent value="history" className="pt-3"><History d={device} /></TabsContent>
            </Tabs>
          </>
        )}
      </SheetContent>
    </Sheet>
  );
}

function Details({ d }: { d: Device }) {
  const { t, lang } = useT();
  const { busy, run } = useAction();
  const [editingAccess, setEditingAccess] = useState(false);
  const access = useApp((s) => s.access.find((a) => a.deviceId === d.id));
  const cut = useApp((s) => s.cuts.find((c) => c.deviceId === d.id));
  const routers = useApp((s) => s.routers);
  const openRouterConnect = useApp((s) => s.openRouterConnect);
  const eligible = !d.isGateway && !d.isLocal && !!d.mac;
  const controllable = canControl(d, routers);
  const isBlocked = !!access && access.mode !== "open";
  const isCut = !!cut;
  const isDisconnected = controllable ? isBlocked || isCut : isCut;
  const toggleDisconnect = () => run(async () => {
    if (controllable) {
      if (isCut) await api.restoreDevices([d.id]);
      await api.setAccess([d.id], isBlocked ? OPEN : BLOCKED, "");
      toast(t("acc.sent"));
    } else if (isCut) {
      await api.restoreDevices([d.id]);
      toast.success(t("cut.restored"));
    } else {
      await api.cutDevices([d.id]);
      toast.success(t("cut.started"));
    }
  });
  return (
    <div className="space-y-4">
      {eligible && (
        <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 p-3">
          <Button size="sm" variant={isDisconnected ? "outline" : "destructive"} disabled={busy} onClick={toggleDisconnect}>
            {isDisconnected ? <Wifi className="size-4" /> : <WifiOff className="size-4" />}
            {t(isDisconnected ? "acc.reconnect" : "acc.disconnect")}
          </Button>
          {controllable ? (
            <>
              <Button size="sm" variant="outline" disabled={busy} onClick={() => setEditingAccess(true)}>
                {t(access ? "acc.change" : "acc.block")}
              </Button>
              <AccessDialog devices={editingAccess ? [d] : []} onClose={() => setEditingAccess(false)} />
            </>
          ) : (
            <Button size="sm" variant="ghost" className="ml-auto text-xs text-muted-foreground" onClick={openRouterConnect}>
              <RouterIcon className="size-3.5" />{t("acc.connect")}
            </Button>
          )}
          {!d.online && !!d.mac && !d.isLocal && (
            <Button size="sm" variant="outline" disabled={busy} onClick={() => {
              void run(async () => {
                toast(t("wol.waking"));
                const r = await api.wakeDevice(d.id);
                if (r.cameOnline) toast.success(t("wol.success", { seconds: ((r.elapsedMs ?? 0) / 1000).toFixed(1) }));
                else toast.info(t("wol.timeout"));
              });
            }}>
              <Power className="size-4" />{t("wol.wake")}
            </Button>
          )}
        </div>
      )}
      <Fields rows={[
        [t("dev.mac"), d.mac && <Mono>{d.mac}</Mono>],
        [t("dev.vendor"), d.vendor ?? (d.macRandomized ? <>{t("dev.randomMac")}<p className="text-muted-foreground">{t("dev.randomMacHint")}</p></> : null)],
        [t("dev.hostname"), d.hostname],
        [t("dev.os"), d.osHint && t(`os.${d.osHint}` as Key)],
        [t("dev.type"), t(`cat.${d.category}`)],
        [t("dev.trustCol"), t(`trust.${d.trust}`)],
        [t("dev.owner"), d.owner],
        [t("dev.group"), d.groupName],
        [t("cut.tab"), cut && <Badge variant="destructive">{t("cut.active")}</Badge>],
        [t("nav.access"), access && <><AccessState access={access} /><p className="text-muted-foreground">{policyText(t, lang, access)}</p></>],
        [t("dev.tags"), d.tags.length > 0 && <span className="flex flex-wrap gap-1">{d.tags.map((x) => <Badge key={x} variant="secondary">{x}</Badge>)}</span>],
        [t("dev.network"), <Mono>{d.networkCidr}</Mono>],
        [t("dev.otherIps"), d.otherIps.length > 0 && <Mono>{d.otherIps.join(", ")}</Mono>],
        ["IPv6", d.ipv6.length > 0 && <Mono>{d.ipv6.map((x) => <span key={x} className="block">{x}</span>)}</Mono>],
        [t("dev.rtt"), d.isLocal ? null : d.rttMs === null ? t("dev.noPing") : `${d.rttMs} ms`],
        [t("dev.onlineFor"), d.online && !d.isLocal ? duration(Date.now() - d.onlineSince, lang) : null],
        [t("dev.services"), d.openPorts.length > 0 && <span className="flex flex-wrap gap-1">{d.openPorts.map((p) => <Badge key={p} variant="outline">{serviceLabel(p)}</Badge>)}</span>],
        [t("dev.method"), t(`method.${d.method}` as Key)],
        [t("dev.confidence"), t(`conf.${d.confidence}`)],
        [t("dev.firstSeen"), dateTime(d.firstSeen, lang)],
        [t("dev.lastSeen"), `${dateTime(d.lastSeen, lang)} (${relative(d.lastSeen, lang)})`],
        [t("dev.description"), d.description && <span className="whitespace-pre-wrap">{d.description}</span>],
      ]} />
      {d.online && !d.isLocal && <Latency deviceId={d.id} />}
    </div>
  );
}

function NmapPanel({ d }: { d: Device }) {
  const { t, lang } = useT();
  const { run } = useAction();
  const nmap = useApp((s) => s.nmap);
  const result = useApp((s) => s.nmapResults[d.id]);
  const scanning = useApp((s) => !!s.nmapScanning[d.id]);
  const runNmapScan = useApp((s) => s.runNmapScan);

  const scan = (profile: NmapProfile) => run(async () => {
    const r = await runNmapScan(d.id, profile);
    toast.success(t("nmap.done", { count: r.ports.length, secs: (r.elapsedMs / 1000).toFixed(1) }));
  });

  if (nmap && !nmap.installed) {
    return (
      <div className="space-y-1.5 rounded-lg border bg-muted/40 p-4 text-sm">
        <p className="font-medium">{t("nmap.missing")}</p>
        <p className="text-xs text-muted-foreground">{t("nmap.missingHint")}</p>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 p-3">
        <Button size="sm" disabled={scanning} onClick={() => void scan("quick")}>
          {scanning ? <Loader2 className="size-4 animate-spin" /> : <Radar className="size-4" />}
          {scanning ? t("nmap.scanning") : t("nmap.quick")}
        </Button>
        <Button size="sm" variant="outline" disabled={scanning} onClick={() => void scan("deep")}>
          {t("nmap.deep")}
        </Button>
        {nmap?.version && <span className="ml-auto text-xs text-muted-foreground">{nmap.version}</span>}
      </div>

      {result ? (
        <div className="space-y-4">
          <p className="text-xs text-muted-foreground">
            {t("nmap.meta", {
              profile: t(`nmap.profile.${result.profile}` as Key),
              secs: (result.elapsedMs / 1000).toFixed(1),
              time: dateTime(result.scannedAt, lang),
            })}
          </p>

          {result.osMatches.length > 0 && (
            <div className="space-y-1.5 rounded-lg border p-3">
              <p className="text-xs font-medium text-muted-foreground">{t("nmap.os")}</p>
              <ul className="space-y-1 text-sm">
                {result.osMatches.slice(0, 3).map((m) => (
                  <li key={m.name} className="flex items-center justify-between gap-2">
                    <span className="truncate">{m.name}</span>
                    <Badge variant="secondary" className="shrink-0 tabular-nums">{m.accuracy}%</Badge>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {result.ports.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t("nmap.noPorts")}</p>
          ) : (
            <div className="overflow-x-auto rounded-lg border">
              <table className="w-full text-left text-xs">
                <thead className="border-b bg-muted/40 text-muted-foreground">
                  <tr>
                    <th className="px-3 py-2 font-medium">{t("nmap.port")}</th>
                    <th className="px-3 py-2 font-medium">{t("nmap.service")}</th>
                    <th className="px-3 py-2 font-medium">{t("nmap.product")}</th>
                  </tr>
                </thead>
                <tbody>
                  {result.ports.map((p) => {
                    const detail = [p.product, p.version, p.extraInfo ? `(${p.extraInfo})` : null].filter(Boolean).join(" ");
                    return (
                      <tr key={`${p.protocol}-${p.port}`} className="border-b last:border-0">
                        <td className="px-3 py-2 whitespace-nowrap"><Mono>{p.port}/{p.protocol}</Mono></td>
                        <td className="px-3 py-2 whitespace-nowrap">{p.service ?? "—"}</td>
                        <td className="px-3 py-2 text-muted-foreground">{detail || "—"}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </div>
      ) : (
        <div className="space-y-3 rounded-lg border border-dashed p-4 text-sm">
          <p className="font-medium">{t("nmap.empty")}</p>
          <p className="text-xs text-muted-foreground">{t("nmap.emptyHint")}</p>
          {d.openPorts.length > 0 && (
            <div className="flex flex-wrap gap-1 pt-1">
              {d.openPorts.map((p) => <Badge key={p} variant="outline">{serviceLabel(p)}</Badge>)}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function EnrichPanel({ d }: { d: Device }) {
  const { t, lang } = useT();
  const { busy, run } = useAction();
  const e = d.enrichment;
  const scan = () => run(async () => {
    toast(t("enrich.scanning"));
    const r = await api.deviceEnrich(d.id);
    const found = !!r.model || !!r.enrichment.ssdp || !!r.enrichment.snmp || r.enrichment.http.length > 0 || r.enrichment.mdnsServices.length > 0;
    if (found) toast.success(t("enrich.done"));
    else toast.info(t("enrich.none"));
  });

  const rows: [string, string | null | undefined][] = [
    [t("enrich.manufacturer"), e.ssdp?.manufacturer],
    [t("enrich.model"), e.ssdp?.modelName ?? d.model],
    [t("enrich.modelNumber"), e.ssdp?.modelNumber],
    [t("enrich.friendlyName"), e.ssdp?.friendlyName],
    [t("enrich.upnpServer"), e.ssdp?.server],
    [t("enrich.snmpName"), e.snmp?.sysName],
    [t("enrich.snmpDescr"), e.snmp?.sysDescr],
    [t("enrich.uptime"), e.snmp?.uptime],
  ];
  const known = rows.filter(([, v]) => v);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 p-3">
        <Button size="sm" disabled={busy} onClick={() => void scan()}>
          {busy ? <Loader2 className="size-4 animate-spin" /> : <Radar className="size-4" />}
          {busy ? t("enrich.scanning") : t(e.scannedAt > 0 ? "enrich.rescan" : "enrich.scan")}
        </Button>
        {e.scannedAt > 0 && <span className="ml-auto text-xs text-muted-foreground">{dateTime(e.scannedAt, lang)}</span>}
      </div>

      {e.scannedAt === 0 ? (
        <div className="space-y-1.5 rounded-lg border border-dashed p-4 text-sm">
          <p className="font-medium">{t("enrich.empty")}</p>
          <p className="text-xs text-muted-foreground">{t("enrich.emptyHint")}</p>
        </div>
      ) : known.length === 0 && e.http.length === 0 && e.mdnsServices.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("enrich.none")}</p>
      ) : (
        <div className="space-y-4">
          {known.length > 0 && (
            <div className="rounded-lg border">
              <dl className="divide-y text-sm">
                {known.map(([label, v]) => (
                  <div key={label} className="flex gap-3 px-3 py-2">
                    <dt className="w-32 shrink-0 text-xs text-muted-foreground">{label}</dt>
                    <dd className="min-w-0 break-words">{v}</dd>
                  </div>
                ))}
              </dl>
            </div>
          )}

          {e.http.length > 0 && (
            <div className="space-y-1.5 rounded-lg border p-3">
              <p className="text-xs font-medium text-muted-foreground">{t("enrich.web")}</p>
              <ul className="space-y-1 text-sm">
                {e.http.map((b) => (
                  <li key={b.port} className="flex items-start gap-2">
                    <Badge variant="outline" className="shrink-0">{b.port}</Badge>
                    <span className="min-w-0 break-words">{[b.title, b.server].filter(Boolean).join(" · ") || "—"}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {e.mdnsServices.length > 0 && (
            <div className="space-y-1.5 rounded-lg border p-3">
              <p className="text-xs font-medium text-muted-foreground">{t("enrich.services")}</p>
              <div className="flex flex-wrap gap-1">
                {e.mdnsServices.map((s) => <Badge key={s} variant="secondary">{s}</Badge>)}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function EditForm({ d }: { d: Device }) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [form, setForm] = useState(() => ({
    name: d.name ?? "", groupName: d.groupName ?? "", owner: d.owner ?? "", description: d.description,
    category: d.category, trust: d.trust, tags: d.tags.join(", "),
  }));
  const put = (patch: Partial<typeof form>) => setForm((f) => ({ ...f, ...patch }));
  const submit = async () => {
    const ok = await run(async () => {
      await api.updateDevice(d.id, {
        ...toUpdate(d), ...form, name: form.name || null, groupName: form.groupName || null, owner: form.owner || null, tags: form.tags.split(","),
      });
      await useApp.getState().refreshDevices();
    });
    if (ok) toast.success(t("common.saved"));
  };
  return (
    <form className="space-y-4" onSubmit={(e) => { e.preventDefault(); void submit(); }}>
      <Field id="d-name" label={t("dev.name")}>
        <Input id="d-name" maxLength={80} placeholder={d.hostname ?? ""} value={form.name} onChange={(e) => put({ name: e.target.value })} />
      </Field>
      <div className="grid grid-cols-2 gap-3">
        <Field id="d-cat" label={t("dev.type")}>
          <Select value={form.category} onValueChange={(v) => put({ category: v as Category })}>
            <SelectTrigger id="d-cat" className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>{CATEGORIES.map((c) => <SelectItem key={c} value={c}>{t(`cat.${c}`)}</SelectItem>)}</SelectContent>
          </Select>
        </Field>
        <Field id="d-trust" label={t("dev.trustCol")}>
          <Select value={form.trust} onValueChange={(v) => put({ trust: v as Trust })}>
            <SelectTrigger id="d-trust" className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>{TRUST.map((c) => <SelectItem key={c} value={c}>{t(`trust.${c}`)}</SelectItem>)}</SelectContent>
          </Select>
        </Field>
      </div>
      <Field id="d-owner" label={t("dev.owner")}>
        <Input id="d-owner" maxLength={80} value={form.owner} onChange={(e) => put({ owner: e.target.value })} />
      </Field>
      <Field id="d-group" label={t("dev.group")}>
        <Input id="d-group" maxLength={40} value={form.groupName} onChange={(e) => put({ groupName: e.target.value })} />
      </Field>
      <Field id="d-tags" label={t("dev.tags")} hint={t("dev.tagsHint")}>
        <Input id="d-tags" value={form.tags} onChange={(e) => put({ tags: e.target.value })} />
      </Field>
      <Field id="d-desc" label={t("dev.description")}>
        <Textarea id="d-desc" rows={4} maxLength={1000} value={form.description} onChange={(e) => put({ description: e.target.value })} />
      </Field>
      <Button type="submit" disabled={busy}>{t("common.save")}</Button>
    </form>
  );
}

export function Field({ id, label, hint, children }: { id: string; label: string; hint?: string; children: React.ReactNode }) {
  return (
    <div className="space-y-1.5">
      <Label htmlFor={id}>{label}</Label>
      {children}
      {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
    </div>
  );
}

function DnsActivity({ d }: { d: Device }) {
  const { t, lang } = useT();
  const [queries, setQueries] = useState<DnsQuery[] | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  useEffect(() => {
    let live = true;
    api.deviceDns(d.id, 100).then((q) => live && setQueries(q), (e) => live && setError(toAppError(e)));
    return () => { live = false; };
  }, [d.id]);

  if (error) return <p className="text-critical">{errorText(t, error)}</p>;
  if (!queries) return <Skeleton className="h-24 w-full" />;

  // Group by detected app
  const appMap = new Map<string, { count: number; domains: string[]; category: string; lastSeen: number }>();
  const unknownDomains: DnsQuery[] = [];
  for (const q of queries) {
    const app = domainToApp(q.domain);
    if (app) {
      const existing = appMap.get(app.name);
      if (existing) {
        existing.count += q.count;
        if (!existing.domains.includes(q.domain)) existing.domains.push(q.domain);
        if (q.lastSeen > existing.lastSeen) existing.lastSeen = q.lastSeen;
      } else {
        appMap.set(app.name, { count: q.count, domains: [q.domain], category: app.category, lastSeen: q.lastSeen });
      }
    } else {
      unknownDomains.push(q);
    }
  }
  const apps = [...appMap.entries()].sort((a, b) => b[1].lastSeen - a[1].lastSeen);

  if (queries.length === 0) {
    return (
      <div className="space-y-2 text-center py-4">
        <p className="text-muted-foreground">{t("dns.empty")}</p>
        <p className="text-xs text-muted-foreground">{t("dns.emptyHint")}</p>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {apps.length > 0 && (
        <div className="space-y-2">
          <h4 className="text-xs font-medium text-muted-foreground uppercase">{t("dns.apps")}</h4>
          <div className="grid gap-2">
            {apps.map(([name, info]) => (
              <div key={name} className="flex items-center justify-between gap-2 rounded-lg border p-2.5">
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-medium text-sm">{name}</span>
                    <Badge variant="outline" className={`text-[10px] ${categoryColor(info.category)}`}>{info.category}</Badge>
                  </div>
                  <p className="text-[10px] text-muted-foreground truncate">{info.domains.slice(0, 3).join(", ")}{info.domains.length > 3 ? ` +${info.domains.length - 3}` : ""}</p>
                </div>
                <div className="text-right shrink-0">
                  <span className="text-xs font-mono">{info.count}×</span>
                  <p className="text-[10px] text-muted-foreground">{relative(info.lastSeen, lang)}</p>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {unknownDomains.length > 0 && (
        <div className="space-y-2">
          <h4 className="text-xs font-medium text-muted-foreground uppercase">{t("dns.domains")}</h4>
          <div className="rounded-md border overflow-auto max-h-48">
            <table className="w-full text-xs">
              <thead className="bg-muted/50 text-left sticky top-0">
                <tr>
                  <th className="px-2 py-1.5 font-medium">{t("dns.domain")}</th>
                  <th className="px-2 py-1.5 font-medium text-right">{t("dns.hits")}</th>
                  <th className="px-2 py-1.5 font-medium text-right">{t("dns.lastSeen")}</th>
                </tr>
              </thead>
              <tbody>
                {unknownDomains.slice(0, 30).map((q) => (
                  <tr key={q.id} className="border-t">
                    <td className="px-2 py-1 font-mono truncate max-w-[200px]">{q.domain}</td>
                    <td className="px-2 py-1 text-right">{q.count}</td>
                    <td className="px-2 py-1 text-right text-muted-foreground">{relative(q.lastSeen, lang)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}

function History({ d }: { d: Device }) {
  const { t, lang } = useT();
  const [events, setEvents] = useState<DeviceEvent[] | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  useEffect(() => {
    let live = true;
    api.deviceHistory(d.id).then((e) => live && setEvents(e), (e) => live && setError(toAppError(e)));
    return () => { live = false; };
  }, [d.id, d.online, d.ip]);
  if (error) return <p className="text-critical">{errorText(t, error)}</p>;
  if (!events) return <Skeleton className="h-24 w-full" />;
  if (events.length === 0) return <p className="text-muted-foreground">{t("dev.noHistory")}</p>;
  return (
    <ol className="space-y-3 border-l pl-4">
      {events.map((e) => (
        <li key={e.id}>
          <p>{t(`ev.${e.kind}` as Key, { ip: e.ip, detail: e.detail })}</p>
          <p className="text-xs text-muted-foreground">{dateTime(e.at, lang)}</p>
        </li>
      ))}
    </ol>
  );
}
