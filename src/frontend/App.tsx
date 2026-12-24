import { CircleAlert } from "lucide-react";
import { Component, lazy, Suspense, useEffect, useRef, type ReactNode } from "react";
import { toast, Toaster } from "sonner";
import { Empty, Panel } from "@/components/common";
import { DeviceSheet } from "@/components/device-sheet";
import { Header } from "@/components/header";
import { UpdateBanner } from "@/components/update-banner";
import { FirstRunWizard } from "@/components/wizard";
import { Sidebar } from "@/components/sidebar";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { alertText, errorText, useT } from "@/i18n";
import { subscribe, useApp, type Page } from "@/stores/app";

const VIEW: Record<Page, React.LazyExoticComponent<() => ReactNode>> = {
  overview: lazy(() => import("@/pages/overview")), devices: lazy(() => import("@/pages/devices")),
  scanner: lazy(() => import("@/pages/scanner")), topology: lazy(() => import("@/pages/topology")),
  access: lazy(() => import("@/pages/access")),
  traffic: lazy(() => import("@/pages/traffic")), alerts: lazy(() => import("@/pages/alerts")),
  history: lazy(() => import("@/pages/history")), settings: lazy(() => import("@/pages/settings")),
};

class Boundary extends Component<{ title: string; children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) { return { error }; }
  render() {
    const { error } = this.state;
    return error ? <Panel><Empty icon={CircleAlert} title={this.props.title} hint={error.message} /></Panel> : this.props.children;
  }
}

const Loading = () => <div className="grid grid-cols-3 gap-4"><Skeleton className="col-span-2 h-80" /><Skeleton className="h-80" /><Skeleton className="col-span-3 h-48" /></div>;

export default function App() {
  const { t, lang } = useT();
  const { page, ready, error, settings, load } = useApp();
  const theme = settings?.theme ?? "dark";
  const tr = useRef(t);
  tr.current = t;

  useEffect(() => {
    void load();
    return subscribe({
      onAlert(a) {
        if (a.severity === "INFO") return;
        const { title, detail } = alertText(tr.current, a);
        (a.severity === "CRITICAL" || a.severity === "HIGH" ? toast.error : toast.warning)(title, { description: detail });
      },
      onScanFinished(s) {
        if (s.status === "failed") toast.error(tr.current("scan.failed", { error: s.error }));
        else if (s.origin === "manual" && s.status === "completed") toast.success(tr.current("scan.done", { found: s.hostsFound, new: s.newDevices }));
        else if (s.status === "cancelled") toast(tr.current("scan.cancelled"));
      },
    });
  }, [load]);
  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
    document.documentElement.lang = lang;
  }, [theme, lang]);

  const View = VIEW[page];
  return (
    <div className="flex h-full flex-col">
      {settings?.firstRun && <FirstRunWizard />}
      <UpdateBanner />
      <div className="flex flex-1 min-h-0">
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col">
        <Header />
        <main className="relative flex-1 overflow-y-auto p-6">
          {error ? <Panel><Empty icon={CircleAlert} title={t("common.loadFailed")} hint={errorText(t, error)} action={<Button onClick={() => load()}>{t("common.retry")}</Button>} /></Panel>
            : !ready ? <Loading />
            : <Boundary key={page} title={t("common.crashed")}><Suspense fallback={<Loading />}><View /></Suspense></Boundary>}
        </main>
      </div>
      <DeviceSheet />
      </div>
      <Toaster theme={theme} position="bottom-right" closeButton style={{
        fontFamily: "var(--font-sans)", "--normal-bg": "var(--popover)", "--normal-text": "var(--popover-foreground)", "--normal-border": "var(--border)",
      } as React.CSSProperties} />
    </div>
  );
}
