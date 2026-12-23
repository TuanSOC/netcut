import { Languages } from "lucide-react";
import { ScanButton } from "@/components/scan-controls";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useAction } from "@/hooks/use-action";
import { useT } from "@/i18n";
import { useApp } from "@/stores/app";

const AUTO = "auto";

export function Header() {
  const { t, lang } = useT();
  const page = useApp((s) => s.page);
  const interfaces = useApp((s) => s.interfaces);
  const activeId = useApp((s) => s.activeId);
  const chosen = useApp((s) => s.settings?.interfaceId ?? null);
  const save = useApp((s) => s.saveSettings);
  const { run } = useAction();
  const active = interfaces.find((i) => i.id === activeId);
  const usable = interfaces.filter((i) => (i.up && i.scanCidr) || i.id === chosen);
  return (
    <header className="flex h-16 shrink-0 items-center gap-3 border-b px-6">
      <h1 className="mr-auto text-lg font-semibold">{t(`nav.${page}`)}</h1>
      <Select value={chosen ?? AUTO} onValueChange={(v) => run(() => save({ interfaceId: v === AUTO ? null : v }))}>
        <SelectTrigger className="w-80" aria-label={t("iface.active")}>
          <SelectValue>{active ? `${active.name}, ${active.scanCidr}` : t("iface.none")}</SelectValue>
        </SelectTrigger>
        <SelectContent align="end">
          <SelectItem value={AUTO}>{t("iface.auto")}</SelectItem>
          {usable.map((i) => (
            <SelectItem key={i.id} value={i.id}>
              {i.name}<span className="text-muted-foreground">{t(`kind.${i.kind}`)}, {i.up ? i.scanCidr : t("iface.down")}</span>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <Button variant="ghost" onClick={() => run(() => save({ language: lang === "vi" ? "en" : "vi" }))} title={t("set.language")}>
        <Languages />{lang === "vi" ? "English" : "Tiếng Việt"}
      </Button>
      <ScanButton />
    </header>
  );
}
