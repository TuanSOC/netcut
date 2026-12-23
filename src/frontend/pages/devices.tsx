import {
  createColumnHelper, flexRender, getCoreRowModel, getPaginationRowModel, getSortedRowModel, useReactTable, type RowSelectionState, type SortingState,
} from "@tanstack/react-table";
import { ArrowDown, ArrowUp, Download, MonitorSmartphone, RotateCcw, Router as RouterIcon, Scissors, SearchX, ShieldCheck, ShieldX } from "lucide-react";
import { useMemo, useState } from "react";
import { toast } from "sonner";
import { CATEGORY_ICON, Empty, Mono, Panel, StatusDot } from "@/components/common";
import { AccessDialog, AccessState, canControl, OPEN } from "@/components/access-dialog";
import { DeviceActions } from "@/components/device-actions";
import { ScanButton, ScanStatus } from "@/components/scan-controls";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useAction } from "@/hooks/use-action";
import { useT, type T } from "@/i18n";
import { dateTime, deviceName, ipToInt, relative } from "@/lib/format";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { CATEGORIES, TRUST, type Device, type ExportKind } from "@/types";

export interface Filters { text: string; status: string; category: string; trust: string; network: string }
export const NO_FILTERS: Filters = { text: "", status: "all", category: "all", trust: "all", network: "all" };

export function filterDevices(devices: Device[], f: Filters): Device[] {
  const words = f.text.toLowerCase().split(/\s+/).filter(Boolean);
  const is = (want: string, have: string) => want === "all" || want === have;
  return devices.filter((d) => {
    if (!is(f.status, d.online ? "online" : "offline") || !is(f.category, d.category)) return false;
    if (!is(f.trust, d.trust) || !is(f.network, d.networkCidr)) return false;
    const hay = [d.name, d.hostname, d.ip, ...d.otherIps, ...d.ipv6, d.mac, d.mac?.replaceAll(":", "-"), d.vendor, d.groupName, d.owner, ...d.tags].join(" ").toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

const col = createColumnHelper<Device>();

function AccessCell({ id }: { id: number }) {
  const { t } = useT();
  const access = useApp((s) => s.access.find((a) => a.deviceId === id));
  const cut = useApp((s) => s.cuts.find((c) => c.deviceId === id));
  return (
    <>
      {cut && <Badge variant="destructive">{t("cut.active")}</Badge>}
      {access && <AccessState access={access} />}
    </>
  );
}

function columns(t: T, lang: "vi" | "en", onOpen: (id: number) => void) {
  return [
    col.display({
      id: "select",
      header: ({ table }) => <Checkbox aria-label={t("acc.selectAll")} checked={table.getIsAllRowsSelected() || (table.getIsSomeRowsSelected() && "indeterminate")} onCheckedChange={(v) => table.toggleAllRowsSelected(!!v)} />,
      cell: ({ row }) => row.getCanSelect() && <Checkbox aria-label={row.original.ip} checked={row.getIsSelected()} onCheckedChange={(v) => row.toggleSelected(!!v)} />,
    }),
    col.accessor((d) => Number(d.online), { id: "status", header: t("dev.status"), cell: (c) => <StatusDot online={c.row.original.online} /> }),
    col.accessor((d) => (deviceName(d) ?? "\uffff").toLowerCase(), {
      id: "name", header: t("dev.name"),
      cell: ({ row: { original: d } }) => (
        <span className="flex items-center gap-2 whitespace-nowrap">
          <button type="button" className={`text-left hover:underline ${deviceName(d) ? "font-medium" : "text-muted-foreground"}`} onClick={() => onOpen(d.id)}>
            {deviceName(d) ?? t("dev.unnamed")}
          </button>
          {d.isGateway && <Badge variant="secondary">{t("dev.gateway")}</Badge>}
          {d.isLocal && <Badge variant="secondary">{t("dev.this")}</Badge>}
          {d.openPorts.length > 0 && <Badge variant="outline" className="tabular-nums">{t("nmap.portsCount", { count: d.openPorts.length })}</Badge>}
          {d.trust === "trusted" && <ShieldCheck className="size-4 shrink-0 text-online" aria-label={t("trust.trusted")} />}
          {d.trust === "flagged" && <ShieldX className="size-4 shrink-0 text-critical" aria-label={t("trust.flagged")} />}
          <AccessCell id={d.id} />
        </span>
      ),
    }),
    col.accessor((d) => ipToInt(d.ip), { id: "ip", header: t("dev.ip"), cell: (c) => <Mono>{c.row.original.ip}</Mono> }),
    col.accessor((d) => d.mac ?? "", { id: "mac", header: t("dev.mac"), cell: (c) => <Mono>{c.getValue()}</Mono> }),
    col.accessor((d) => d.vendor ?? "", {
      id: "vendor", header: t("dev.vendor"),
      cell: ({ row: { original: d } }) => <span className="block max-w-36 truncate" title={d.vendor ?? undefined}>
        {d.vendor ?? <span className="text-muted-foreground">{d.macRandomized ? t("dev.randomMac") : ""}</span>}</span>,
    }),
    col.accessor("category", {
      header: t("dev.type"),
      cell: (c) => { const Icon = CATEGORY_ICON[c.getValue()]; return <span className="flex items-center gap-2 whitespace-nowrap"><Icon className="size-4 text-muted-foreground" />{t(`cat.${c.getValue()}`)}</span>; },
    }),
    ...(["firstSeen", "lastSeen"] as const).map((k) => col.accessor(k, {
      header: t(`dev.${k}`),
      cell: (c) => <span className="whitespace-nowrap text-muted-foreground" title={dateTime(c.getValue(), lang)}>{relative(c.getValue(), lang)}</span>,
    })),
    col.display({ id: "actions", header: t("dev.actions"), cell: (c) => <DeviceActions device={c.row.original} /> }),
  ];
}

export default function Devices() {
  const { t, lang } = useT();
  const devices = useApp((s) => s.devices);
  const select = useApp((s) => s.select);
  const openRouterConnect = useApp((s) => s.openRouterConnect);
  const { busy, run } = useAction();
  const [filters, setFilters] = useState(NO_FILTERS);
  const [sorting, setSorting] = useState<SortingState>([{ id: "ip", desc: false }]);
  const routers = useApp((s) => s.routers);
  const cuts = useApp((s) => s.cuts);
  const pcap = useApp((s) => s.pcap);
  const canCut = !!pcap?.installed && !!pcap?.elevated;
  const selectable = (d: Device) => !d.isGateway && !d.isLocal && !!d.mac;
  const [selected, setSelected] = useState<RowSelectionState>({});
  const [blocking, setBlocking] = useState<Device[]>([]);
  const data = useMemo(() => filterDevices(devices, filters), [devices, filters]);
  const cols = useMemo(() => columns(t, lang, select), [t, lang, select]);
  const table = useReactTable({
    data, columns: cols, state: { sorting, rowSelection: selected }, onSortingChange: setSorting,
    onRowSelectionChange: setSelected, enableRowSelection: (r) => selectable(r.original), getRowId: (d) => String(d.id),
    getCoreRowModel: getCoreRowModel(), getSortedRowModel: getSortedRowModel(), getPaginationRowModel: getPaginationRowModel(),
    autoResetPageIndex: false, initialState: { pagination: { pageSize: 50 } },
  });
  const put = (patch: Partial<Filters>) => { setFilters((f) => ({ ...f, ...patch })); table.setPageIndex(0); };
  const networks = [...new Set(devices.map((d) => d.networkCidr))].sort();
  const exportAs = (kind: ExportKind) => run(async () => {
    const path = await api.exportData(kind);
    if (path) toast.success(t("dev.exported", { path }));
  });
  const pick = (key: "status" | "category" | "trust" | "network", any: string, options: [string, string][]) => (
    <Select value={filters[key]} onValueChange={(v) => put({ [key]: v })}>
      <SelectTrigger aria-label={any}><SelectValue /></SelectTrigger>
      <SelectContent><SelectItem value="all">{any}</SelectItem>{options.map(([v, l]) => <SelectItem key={v} value={v}>{l}</SelectItem>)}</SelectContent>
    </Select>
  );
  if (devices.length === 0) {
    return <Panel><div className="p-4 empty:hidden"><ScanStatus /></div><Empty icon={MonitorSmartphone} title={t("dev.empty")} hint={t("dev.emptyHint")} action={<ScanButton />} /></Panel>;
  }
  // Only what the filters still show: hidden rows must not be blocked by surprise.
  const chosen = data.filter((d) => selected[d.id] && selectable(d));
  const chosenControllable = chosen.filter((d) => canControl(d, routers));
  const { pageIndex } = table.getState().pagination;
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        <Input type="search" className="w-80" placeholder={t("dev.search")} aria-label={t("dev.search")} value={filters.text} onChange={(e) => put({ text: e.target.value })} />
        {pick("status", t("dev.anyStatus"), [["online", t("status.online")], ["offline", t("status.offline")]])}
        {pick("category", t("dev.anyType"), CATEGORIES.map((c) => [c, t(`cat.${c}`)]))}
        {pick("trust", t("dev.anyTrust"), TRUST.map((c) => [c, t(`trust.${c}`)]))}
        {networks.length > 1 && pick("network", t("dev.anyNetwork"), networks.map((n) => [n, n]))}
        <span className="ml-auto text-muted-foreground tabular-nums">{t("dev.count", { count: data.length })}</span>
        <DropdownMenu>
          <DropdownMenuTrigger asChild><Button variant="outline" disabled={busy}><Download />{t("dev.export")}</Button></DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem onSelect={() => exportAs("csv")}>{t("dev.exportCsv")}</DropdownMenuItem>
            <DropdownMenuItem onSelect={() => exportAs("json")}>{t("dev.exportJson")}</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <ScanStatus />
      {cuts.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-destructive/40 bg-destructive/10 px-4 py-2 text-sm">
          <span className="flex items-center gap-2 font-medium text-destructive">
            <Scissors className="size-4 shrink-0" />
            {t("cut.activeCount", { count: cuts.length })}
          </span>
          <Button size="sm" variant="outline" disabled={busy} onClick={() => run(async () => { await api.restoreAllCuts(); toast.success(t("cut.restored")); })}>
            <RotateCcw className="size-3.5" />{t("cut.restoreAll")}
          </Button>
        </div>
      )}
      {routers.length === 0 && !canCut && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border bg-card px-4 py-2.5 text-sm">
          <span className="flex items-center gap-2 text-muted-foreground">
            <RouterIcon className="size-4 shrink-0" />
            {t("acc.connectHint")}
          </span>
          <Button size="sm" variant="outline" onClick={openRouterConnect}>{t("acc.connect")}</Button>
        </div>
      )}
      {chosen.length > 0 && (
        <div className="flex flex-wrap items-center gap-2 rounded-lg border bg-card px-4 py-2">
          <span className="mr-auto">{t("acc.selected", { count: chosen.length })}</span>
          <Button size="sm" variant="destructive" disabled={busy} onClick={async () => { if (await run(async () => { await api.cutDevices(chosen.map((d) => d.id)); toast.success(t("cut.started")); })) setSelected({}); }}>
            <Scissors className="size-3.5" />{t("cut.cut")}
          </Button>
          <Button size="sm" variant="outline" disabled={busy} onClick={async () => { if (await run(async () => { await api.restoreDevices(chosen.map((d) => d.id)); toast.success(t("cut.restored")); })) setSelected({}); }}>
            <RotateCcw className="size-3.5" />{t("cut.restore")}
          </Button>
          {chosenControllable.length > 0 && (
            <>
              <Button size="sm" onClick={() => setBlocking(chosenControllable)}>{t("acc.block")}</Button>
              <Button size="sm" variant="outline" disabled={busy} onClick={async () => { if (await run(() => api.setAccess(chosenControllable.map((d) => d.id), OPEN, ""))) setSelected({}); }}>{t("acc.unblock")}</Button>
            </>
          )}
          <Button size="sm" variant="ghost" onClick={() => setSelected({})}>{t("acc.clearSelection")}</Button>
        </div>
      )}
      <AccessDialog devices={blocking} onClose={() => { setBlocking([]); setSelected({}); }} />
      <Panel>
        {data.length === 0 ? (
          <Empty icon={SearchX} title={t("dev.noMatch")} action={<Button variant="outline" onClick={() => put(NO_FILTERS)}>{t("dev.clear")}</Button>} />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left">
              <thead className="text-xs text-muted-foreground">
                {table.getHeaderGroups().map((g) => (
                  <tr key={g.id} className="border-b">
                    {g.headers.map((h) => {
                      const dir = h.column.getIsSorted();
                      const text = flexRender(h.column.columnDef.header, h.getContext());
                      return (
                        <th key={h.id} className="px-3 py-2 font-medium whitespace-nowrap last:sticky last:right-0 last:bg-card" aria-sort={dir ? (dir === "asc" ? "ascending" : "descending") : undefined}>
                          {h.column.getCanSort()
                            ? <button type="button" className="flex items-center gap-1 hover:text-foreground" onClick={h.column.getToggleSortingHandler()}>{text}{dir === "asc" && <ArrowUp className="size-3" />}{dir === "desc" && <ArrowDown className="size-3" />}</button>
                            : text}
                        </th>
                      );
                    })}
                  </tr>
                ))}
              </thead>
              <tbody>
                {table.getRowModel().rows.map((r) => (
                  <tr key={r.id} className="group border-b last:border-0 hover:bg-muted" onDoubleClick={() => select(r.original.id)}>
                    {r.getVisibleCells().map((c) => <td key={c.id} className="px-3 py-1.5 last:sticky last:right-0 last:bg-card group-hover:last:bg-muted">{flexRender(c.column.columnDef.cell, c.getContext())}</td>)}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Panel>
      {table.getPageCount() > 1 && (
        <div className="flex items-center justify-end gap-3">
          <span className="text-muted-foreground">{t("common.page", { page: pageIndex + 1, pages: table.getPageCount() })}</span>
          <Button variant="outline" size="sm" disabled={!table.getCanPreviousPage()} onClick={() => table.previousPage()}>{t("common.prev")}</Button>
          <Button variant="outline" size="sm" disabled={!table.getCanNextPage()} onClick={() => table.nextPage()}>{t("common.next")}</Button>
        </div>
      )}
    </div>
  );
}
