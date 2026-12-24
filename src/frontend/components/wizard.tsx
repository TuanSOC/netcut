import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useNetwork } from "@/hooks/use-network";
import { useT } from "@/i18n";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";

type Step = "welcome" | "scan" | "done";

export function FirstRunWizard() {
  const { t } = useT();
  const [step, setStep] = useState<Step>("welcome");
  const interfaces = useApp((s) => s.interfaces);
  const save = useApp((s) => s.saveSettings);
  const { active } = useNetwork();

  const complete = () => save({ firstRun: false });
  const steps: Step[] = ["welcome", "scan", "done"];
  const idx = steps.indexOf(step);

  return (
    <div className="fixed inset-0 z-50 bg-background/95 flex items-center justify-center">
      <div className="w-full max-w-lg p-8 space-y-6">
        <div className="flex gap-2 justify-center">
          {steps.map((_, i) => (
            <div key={i} className={`h-2 w-16 rounded-full ${idx >= i ? "bg-primary" : "bg-muted"}`} />
          ))}
        </div>

        {step === "welcome" && (
          <div className="space-y-4 text-center">
            <h2 className="text-2xl font-bold">{t("wizard.title")}</h2>
            <p className="text-muted-foreground">{t("wizard.desc")}</p>
            {interfaces.length > 0 && (
              <div className="text-left space-y-1">
                <label className="text-sm font-medium">{t("wizard.selectAdapter")}</label>
                <select className="w-full rounded border px-3 py-2 bg-background">
                  {interfaces.map((iface) => (
                    <option key={iface.id} value={iface.id}>
                      {iface.name} — {iface.kind} {active?.id === iface.id ? `(${t("iface.active")})` : ""}
                    </option>
                  ))}
                </select>
              </div>
            )}
            <div className="flex gap-2 justify-center">
              <Button variant="ghost" onClick={complete}>{t("wizard.skip")}</Button>
              <Button onClick={() => setStep("scan")}>{t("wizard.getStarted")}</Button>
            </div>
          </div>
        )}

        {step === "scan" && (
          <div className="space-y-4 text-center">
            <h2 className="text-xl font-bold">{t("wizard.scanTitle")}</h2>
            <p className="text-muted-foreground">{t("wizard.scanDesc")}</p>
            <Button onClick={async () => {
              try { await api.startScan({ cidr: null }); } catch {}
              setStep("done");
            }}>{t("scan.start")}</Button>
            <div>
              <Button variant="ghost" size="sm" onClick={complete}>{t("wizard.skip")}</Button>
            </div>
          </div>
        )}

        {step === "done" && (
          <div className="space-y-4 text-center">
            <h2 className="text-xl font-bold">{t("wizard.doneTitle")}</h2>
            <p className="text-muted-foreground">{t("wizard.doneDesc")}</p>
            <Button onClick={complete}>{t("wizard.finish")}</Button>
          </div>
        )}
      </div>
    </div>
  );
}
