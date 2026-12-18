import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router-dom";
import { Database } from "lucide-react";
import { ROUTES } from "@/lib/routes";
import { useToast } from "@/hooks/use-toast";
import { postgresConnectionString, usePostgresStatus } from "@/lib/postgres";
import { ServiceCard } from "./service-card";
import { StatusBadge } from "./status-badge";
import { ServiceOverflowMenu } from "./service-overflow-menu";
import { ServiceActions, StartIcon, StopIcon } from "./service-actions";

interface PostgresServiceProps {
  compact?: boolean;
}

/** Self-contained card: PostgreSQL status is polled by its own hook. */
export function PostgresService({ compact = false }: PostgresServiceProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { toast } = useToast();
  const { status, busy, toggle } = usePostgresStatus();
  const port = status.port ?? 5432;
  const title = t("services.postgres.title", "PostgreSQL");

  const copyConnection = async () => {
    try {
      await navigator.clipboard.writeText(postgresConnectionString(port));
      toast({ title: t("databases.copied", "Copied"), description: postgresConnectionString(port) });
    } catch (err) {
      toast({ title: t("common.error", "Error"), description: String(err), variant: "destructive" });
    }
  };

  return (
    <ServiceCard
      title={title}
      description={t("services.postgres.description", "Advanced relational database server")}
      icon={Database}
      iconColor="text-primary"
      isRunning={status.running}
      compact={compact}
      delay={0.15}
      header={
        <div className="flex items-center gap-1">
          <StatusBadge running={status.running} state={status.state} />
          <ServiceOverflowMenu
            label={title}
            groups={[
              { items: [{ label: t("actions.workspace", "Workspace"), onSelect: () => navigate(ROUTES.postgres.path) }] },
              {
                items: [
                  { label: t("navigation.databases", "Databases"), onSelect: () => navigate(ROUTES.postgresDatabases.path) },
                  { label: t("actions.config", "Config"), onSelect: () => navigate(ROUTES.postgresConfig.path) },
                  { label: t("actions.logs", "Logs"), onSelect: () => navigate(ROUTES.postgresLogs.path) },
                ],
              },
              { items: [{ label: t("actions.copy", "Copy connection"), onSelect: copyConnection, disabled: !status.running }] },
            ]}
          />
        </div>
      }
    >
      <div className="space-y-4">
        <div className="grid grid-cols-2 gap-4 text-sm">
          <div>
            <span className="text-muted-foreground">{t("common.port", "Port")}:</span>
            <span className="ml-2 font-mono">{port}</span>
          </div>
          {status.version && (
            <div>
              <span className="text-muted-foreground">{t("common.version", "Version")}:</span>
              <span className="ml-2 font-mono">{status.version}</span>
            </div>
          )}
        </div>
        <ServiceActions
          actions={[
            {
              icon: status.running ? <StopIcon /> : <StartIcon />,
              label: busy
                ? t("common.loading", "Loading...")
                : status.running
                  ? t("actions.stop", "Stop")
                  : t("actions.start", "Start"),
              onClick: () => void toggle(),
              disabled: busy,
              variant: status.running ? ("destructive" as const) : ("default" as const),
            },
          ]}
          loading={busy}
          compact={compact}
          layout="row"
        />
      </div>
    </ServiceCard>
  );
}
