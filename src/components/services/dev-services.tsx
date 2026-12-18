import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Database, ExternalLink, FileText, Mail, MemoryStick, Play, Square } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { StatusBadge } from "./status-badge";
import { useToast } from "@/hooks/use-toast";
import { openExternalUrl, safeInvoke } from "@/lib/tauri";
import { DEV, useDevServices, type DevService } from "@/lib/devtools";
import { DevLogDialog } from "./dev-log-dialog";

const ICONS = { redis: MemoryStick, mongodb: Database, mailpit: Mail } as const;
const NOTES: Record<string, string> = {
  redis: "In-memory cache and queue server",
  mongodb: "Document database",
  mailpit: "Catches outgoing mail (SMTP) and shows it in a web inbox",
};

/** Redis / MongoDB / Mailpit cards, driven by one polled list. */
export function DevServices() {
  const { t } = useTranslation();
  const { toast } = useToast();
  const { data, refresh } = useDevServices();
  const [busy, setBusy] = useState<string | null>(null);
  const [logKey, setLogKey] = useState<string | null>(null);

  const toggle = async (svc: DevService) => {
    setBusy(svc.id);
    try {
      await safeInvoke(svc.running ? DEV.stopService : DEV.startService, { id: svc.id });
    } catch (err) {
      toast({ title: svc.name, description: String(err), variant: "destructive" });
    } finally {
      setBusy(null);
      void refresh();
    }
  };

  return (
    <>
      {data.map((svc) => {
        const Icon = ICONS[svc.id as keyof typeof ICONS] ?? Database;
        return (
          <Card key={svc.id}>
            <CardHeader className="pb-3">
              <div className="flex items-center justify-between gap-2">
                <CardTitle className="flex items-center gap-2 text-base">
                  <Icon className="h-4 w-4 text-primary" />
                  {svc.name}
                </CardTitle>
                {svc.installed ? (
                  <StatusBadge running={svc.running} state={busy === svc.id ? (svc.running ? "stopping" : "starting") : svc.running ? "running" : "stopped"} />
                ) : (
                  <span className="rounded-full bg-muted px-2 py-0.5 text-xs text-muted-foreground">{t("devtools.notInstalled", "Not installed")}</span>
                )}
              </div>
              <CardDescription className="text-xs">{t(`devtools.${svc.id}.desc`, NOTES[svc.id] ?? "")}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              {svc.installed ? (
                <>
                  <dl className="grid grid-cols-2 gap-2 text-sm">
                    <div><dt className="text-muted-foreground">{t("common.port", "Port")}</dt><dd className="font-mono">{svc.port}{svc.web_url ? " / 8025" : ""}</dd></div>
                    <div><dt className="text-muted-foreground">PID</dt><dd className="font-mono">{svc.pid ?? "-"}</dd></div>
                  </dl>
                  {svc.version && <p className="truncate text-xs text-muted-foreground" title={svc.version}>{svc.version}</p>}
                  <div className="flex gap-2">
                    <Button size="sm" className="flex-1" variant={svc.running ? "destructive" : "default"} disabled={busy === svc.id} onClick={() => void toggle(svc)}>
                      {svc.running ? <Square className="mr-2 h-4 w-4" /> : <Play className="mr-2 h-4 w-4" />}
                      {svc.running ? t("actions.stop", "Stop") : t("actions.start", "Start")}
                    </Button>
                    {svc.web_url && svc.running && (
                      <Button size="sm" variant="outline" onClick={() => void openExternalUrl(svc.web_url!)}><ExternalLink className="h-4 w-4" /></Button>
                    )}
                    <Button size="sm" variant="outline" title={t("navigation.logs", "Logs")} onClick={() => setLogKey(svc.id)}><FileText className="h-4 w-4" /></Button>
                  </div>
                </>
              ) : (
                <p className="text-xs text-muted-foreground">{svc.install_hint}</p>
              )}
            </CardContent>
          </Card>
        );
      })}
      <DevLogDialog logKey={logKey} onClose={() => setLogKey(null)} />
    </>
  );
}
