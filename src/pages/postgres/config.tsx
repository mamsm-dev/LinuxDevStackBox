import { useTranslation } from "react-i18next";
import { WorkspaceConfigEditor } from "../services/_shared/workspace-config-editor";

export function PostgresConfigPage() {
  const { t } = useTranslation();
  return (
    <WorkspaceConfigEditor
      service="postgres"
      title={t("postgres.config.title", "PostgreSQL Configuration")}
      filename="~/.local/share/linuxdevstackbox/config/postgresql.conf"
      language="ini"
    />
  );
}

export default PostgresConfigPage;
