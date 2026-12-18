import { Database, FileCog, FileText, HardDriveDownload, LayoutDashboard, Users } from "lucide-react";
import { useTranslation } from "react-i18next";
import { ServiceWorkspaceLayout } from "@/components/service-workspace-layout";
import { ServiceWorkspaceHeader } from "@/components/service-workspace-header";
import { ROUTES } from "@/lib/routes";

export function PostgresLayout() {
  const { t } = useTranslation();
  const tabs = [
    { to: ROUTES.postgres.path, label: t("workspace.overview", "Overview"), icon: LayoutDashboard, end: true },
    { to: ROUTES.postgresDatabases.path, label: t("navigation.databases", "Databases"), icon: Database },
    { to: ROUTES.postgresRoles.path, label: t("navigation.postgresRoles", "Roles"), icon: Users },
    { to: ROUTES.postgresBackups.path, label: t("navigation.dbBackups", "Backups"), icon: HardDriveDownload },
    { to: ROUTES.postgresLogs.path, label: t("navigation.logs", "Logs"), icon: FileText },
    { to: ROUTES.postgresConfig.path, label: t("navigation.config", "Config"), icon: FileCog },
  ];
  return (
    <ServiceWorkspaceLayout
      tabs={tabs}
      header={
        <ServiceWorkspaceHeader
          icon={Database}
          title={t("navigation.postgres", "PostgreSQL")}
          description={t("workspace.postgres.description", "PostgreSQL server, databases, roles and backups.")}
        />
      }
    />
  );
}

export default PostgresLayout;
