import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { motion } from "framer-motion";
import { useNavigate } from "react-router-dom";
import { Copy, Database, ExternalLink, Play, RefreshCw, Square, Users } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { StatusBadge } from "@/components/services/status-badge";
import { useToast } from "@/hooks/use-toast";
import { openExternalUrl, safeInvoke } from "@/lib/tauri";
import { ROUTES } from "@/lib/routes";
import { PG, postgresConnectionString, usePostgresStatus, type PgAdminStatus } from "@/lib/postgres";

export function PostgresOverviewPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { toast } = useToast();
  const { status, busy, toggle, refresh } = usePostgresStatus();
  const [pgadmin, setPgadmin] = useState<PgAdminStatus | null>(null);
  const [pgadminBusy, setPgadminBusy] = useState<"install" | "start" | "stop" | null>(null);
  const port = status.port ?? 5432;

  const loadPgadmin = useCallback(async () => {
    try {
      setPgadmin(await safeInvoke<PgAdminStatus>(PG.pgadminStatus, undefined, { fresh: true }));
    } catch {
      /* ignore */
    }
  }, []);

  useEffect(() => {
    void loadPgadmin();
    const id = window.setInterval(() => void loadPgadmin(), 5000);
    return () => window.clearInterval(id);
  }, [loadPgadmin]);

  const runPgadmin = async (action: "install" | "start" | "stop") => {
    setPgadminBusy(action);
    try {
      if (action === "install") {
        await safeInvoke(PG.pgadminInstall);
        await safeInvoke(PG.pgadminStart);
      } else {
        await safeInvoke(action === "start" ? PG.pgadminStart : PG.pgadminStop);
      }
      const latest = await safeInvoke<PgAdminStatus>(PG.pgadminStatus, undefined, { fresh: true });
      setPgadmin(latest);
      if (action !== "stop" && latest?.running) await openExternalUrl(latest.url);
    } catch (err) {
      toast({ title: "pgAdmin 4", description: String(err), variant: "destructive" });
    } finally {
      setPgadminBusy(null);
      void loadPgadmin();
    }
  };

  const copyConnection = async () => {
    try {
      await navigator.clipboard.writeText(postgresConnectionString(port));
      toast({ title: t("databases.copied", "Copied"), description: postgresConnectionString(port) });
    } catch (err) {
      toast({ title: t("common.error", "Error"), description: String(err), variant: "destructive" });
    }
  };

  const running = status.running;

  return (
    <motion.div initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.2 }} className="space-y-4">
      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2">
                {t("mysql.status", "Status")}
                <StatusBadge running={running} state={status.state} />
              </CardTitle>
              <CardDescription>
                {t("postgres.description", "PostgreSQL database server on 127.0.0.1 (local connections are trusted).")}
              </CardDescription>
            </div>
            <div className="flex items-center gap-2">
              <Button size="sm" variant="outline" onClick={() => void refresh()} disabled={busy}>
                <RefreshCw className="mr-2 h-4 w-4" />
                {t("actions.refresh", "Refresh")}
              </Button>
              <Button size="sm" onClick={() => void toggle()} disabled={busy}>
                {running ? <Square className="mr-2 h-4 w-4" /> : <Play className="mr-2 h-4 w-4" />}
                {running ? t("actions.stop", "Stop") : t("actions.start", "Start")}
              </Button>
            </div>
          </div>
        </CardHeader>
        <CardContent>
          <dl className="grid grid-cols-2 gap-4 text-sm sm:grid-cols-4">
            <div><dt className="text-muted-foreground">PID</dt><dd className="font-mono">{status.pid ?? "-"}</dd></div>
            <div><dt className="text-muted-foreground">{t("common.port", "Port")}</dt><dd className="font-mono">{port}</dd></div>
            <div><dt className="text-muted-foreground">{t("common.version", "Version")}</dt><dd className="font-mono">{status.version ?? "-"}</dd></div>
            <div><dt className="text-muted-foreground">{t("postgres.user", "User")}</dt><dd className="font-mono">postgres</dd></div>
          </dl>
          <div className="mt-4 flex items-center gap-2">
            <code className="rounded bg-muted px-2 py-1 font-mono text-xs">{postgresConnectionString(port)}</code>
            <Button size="sm" variant="ghost" onClick={() => void copyConnection()} disabled={!running}>
              <Copy className="h-4 w-4" />
            </Button>
          </div>
        </CardContent>
      </Card>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
        <Card className="flex flex-col">
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base"><Database className="h-4 w-4" />{t("navigation.databases", "Databases")}</CardTitle>
            <CardDescription className="text-xs">{t("postgres.databasesDesc", "Create, browse and drop databases.")}</CardDescription>
          </CardHeader>
          <CardContent className="mt-auto">
            <Button variant="outline" size="sm" className="w-full" onClick={() => navigate(ROUTES.postgresDatabases.path)}>{t("actions.open", "Open")}</Button>
          </CardContent>
        </Card>
        <Card className="flex flex-col">
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base"><Users className="h-4 w-4" />{t("navigation.postgresRoles", "Roles")}</CardTitle>
            <CardDescription className="text-xs">{t("postgres.rolesDesc", "Manage login roles and passwords.")}</CardDescription>
          </CardHeader>
          <CardContent className="mt-auto">
            <Button variant="outline" size="sm" className="w-full" onClick={() => navigate(ROUTES.postgresRoles.path)}>{t("actions.open", "Open")}</Button>
          </CardContent>
        </Card>
        <Card className="flex flex-col">
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base"><ExternalLink className="h-4 w-4" />pgAdmin 4</CardTitle>
            <CardDescription className="text-xs">
              {pgadmin?.installed
                ? t("postgres.pgadminReady", "Web administration tool for PostgreSQL.")
                : t("postgres.pgadminInstallDesc", "Not installed. Installs into a private Python environment (needs Python 3 and internet).")}
            </CardDescription>
          </CardHeader>
          <CardContent className="mt-auto flex gap-2">
            {!pgadmin?.installed ? (
              <Button size="sm" className="w-full" disabled={pgadminBusy !== null || pgadmin?.installing} onClick={() => void runPgadmin("install")}>
                {pgadminBusy === "install" || pgadmin?.installing ? t("postgres.installing", "Installing... (a few minutes)") : t("postgres.installPgadmin", "Install pgAdmin 4")}
              </Button>
            ) : pgadmin.running ? (
              <>
                <Button size="sm" className="flex-1" onClick={() => void openExternalUrl(pgadmin.url)}>{t("actions.open", "Open")}</Button>
                <Button size="sm" variant="outline" disabled={pgadminBusy !== null} onClick={() => void runPgadmin("stop")}>{t("actions.stop", "Stop")}</Button>
              </>
            ) : (
              <Button size="sm" className="w-full" disabled={pgadminBusy !== null} onClick={() => void runPgadmin("start")}>
                {pgadminBusy === "start" ? t("common.loading", "Loading...") : t("actions.start", "Start")}
              </Button>
            )}
          </CardContent>
        </Card>
      </div>
      {pgadmin?.installed && (
        <p className="text-xs text-muted-foreground">
          {t("postgres.pgadminHint", "In pgAdmin add a server: host 127.0.0.1, port {{port}}, user postgres, no password.", { port })}
        </p>
      )}
    </motion.div>
  );
}

export default PostgresOverviewPage;
