import { Download, X } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { useT } from "@/i18n";
import { api } from "@/services/api";

export function UpdateBanner() {
  const { t } = useT();
  const [version, setVersion] = useState<string | null>(null);
  const [dismissed, setDismissed] = useState(false);
  const [installing, setInstalling] = useState(false);

  useEffect(() => {
    api.checkUpdate().then(setVersion).catch(() => {});
    const id = setInterval(() => { api.checkUpdate().then(setVersion).catch(() => {}); }, 6 * 60 * 60_000);
    return () => clearInterval(id);
  }, []);

  if (!version || dismissed) return null;

  return (
    <div className="bg-blue-600 text-white px-4 py-2 flex items-center justify-between text-sm">
      <span>{t("update.available", { version })}</span>
      <div className="flex gap-2">
        <Button size="sm" variant="secondary" disabled={installing} onClick={async () => {
          setInstalling(true);
          try { await api.installUpdate(); } catch { setInstalling(false); }
        }}>
          <Download className="mr-1 h-3 w-3" />
          {installing ? t("update.downloading") : t("update.install")}
        </Button>
        <Button size="sm" variant="ghost" className="text-white hover:text-white/80" onClick={() => setDismissed(true)}>
          <X className="h-4 w-4" />
        </Button>
      </div>
    </div>
  );
}
