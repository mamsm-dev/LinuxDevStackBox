import { useTranslation } from "react-i18next";
import { Card, CardContent } from "@/components/ui/card";
import { Button } from "@/components/ui/button";

export function PostgresRequired({ running, busy, onStart }: { running: boolean; busy: boolean; onStart: () => void }) {
  const { t } = useTranslation();
  if (running) return null;
  return (
    <Card>
      <CardContent className="flex flex-wrap items-center justify-between gap-3 p-4">
        <p className="text-sm text-muted-foreground">
          {t("postgres.required", "PostgreSQL is not running. Start it to manage databases and roles.")}
        </p>
        <Button size="sm" onClick={onStart} disabled={busy}>
          {t("actions.start", "Start")}
        </Button>
      </CardContent>
    </Card>
  );
}
