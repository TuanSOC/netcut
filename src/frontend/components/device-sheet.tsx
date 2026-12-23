import { Router as RouterIcon, Wifi, WifiOff } from "lucide-react";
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
import { dateTime, deviceName, duration, relative, serviceLabel } from "@/lib/format";
import { api, toAppError } from "@/services/api";
import { useApp } from "@/stores/app";
import { CATEGORIES, TRUST, type AppError, type Category, type Device, type DeviceEvent, type Trust } from "@/types";

export function DeviceSheet() {
  const { t } = useT();
  const id = useApp((s) => s.selectedDevice);
  const device = useApp((s) => s.devices.find((d) => d.id === s.selectedDevice));
  const select = useApp((s) => s.select);
  return (
    <Sheet open={!!device} onOpenChange={(open) => !open && select(null)}>
      <SheetContent className="w-[28rem] gap-0 overflow-y-auto sm:max-w-[28rem]">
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
                <TabsTrigger value="edit">{t("dev.edit")}</TabsTrigger>
                <TabsTrigger value="history">{t("dev.history")}</TabsTrigger>
              </TabsList>
              <TabsContent value="info" className="pt-3"><Details d={device} /></TabsContent>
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
  const routers = useApp((s) => s.routers);
  const openRouterConnect = useApp((s) => s.openRouterConnect);
  const controllable = canControl(d, routers);
  const isBlocked = !!access && access.mode !== "open";
  const needsRouter = !d.isGateway && !d.isLocal && !!d.mac && !controllable;
  const toggleAccess = () => run(async () => {
    await api.setAccess([d.id], isBlocked ? OPEN : BLOCKED, "");
    toast(t("acc.sent"));
  });
  return (
    <div className="space-y-4">
      {controllable && (
        <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 p-3">
          <Button size="sm" variant={isBlocked ? "outline" : "destructive"} disabled={busy} onClick={toggleAccess}>
            {isBlocked ? <Wifi className="size-4" /> : <WifiOff className="size-4" />}
            {t(isBlocked ? "acc.reconnect" : "acc.disconnect")}
          </Button>
          <Button size="sm" variant="outline" disabled={busy} onClick={() => setEditingAccess(true)}>
            {t(access ? "acc.change" : "acc.block")}
          </Button>
          <AccessDialog devices={editingAccess ? [d] : []} onClose={() => setEditingAccess(false)} />
        </div>
      )}
      {needsRouter && (
        <div className="flex items-center justify-between gap-3 rounded-lg border bg-muted/40 p-3 text-xs">
          <span className="text-muted-foreground">{t("acc.connectHint")}</span>
          <Button size="sm" variant="outline" className="shrink-0" onClick={openRouterConnect}>
            <RouterIcon className="size-3.5" />{t("acc.connect")}
          </Button>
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
