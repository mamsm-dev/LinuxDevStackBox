import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { safeInvoke } from "@/lib/tauri";
import { TAURI_COMMANDS } from "@/lib/commands";

export function PostgresLogsPage() {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const [auto, setAuto] = useState(true);
  const box = useRef<HTMLPreElement>(null);

  const load = useCallback(async () => {
    try {
      const data = await safeInvoke<string>(TAURI_COMMANDS.services.getServiceLogs, { service: "postgres" }, { fresh: true });
      setText(data ?? "");
    } catch (err) {
      setText(String(err));
    }
  }, []);

  useEffect(() => {
    void load();
    if (!auto) return;
    const id = window.setInterval(() => void load(), 3000);
    return () => window.clearInterval(id);
  }, [auto, load]);

  useEffect(() => {
    if (auto && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [text, auto]);

  return (
    <Card>
      <CardHeader className="flex flex-row items-center justify-between space-y-0">
        <div>
          <CardTitle>{t("postgres.logs.title", "PostgreSQL log")}</CardTitle>
          <CardDescription>{t("postgres.logs.description", "Last 1000 lines of postgres.log.")}</CardDescription>
        </div>
        <div className="flex items-center gap-2">
          <Button size="sm" variant={auto ? "default" : "outline"} onClick={() => setAuto((v) => !v)}>
            {t("logs.autoRefresh", "Auto refresh")}
          </Button>
          <Button size="sm" variant="outline" onClick={() => void load()}>
            <RefreshCw className="mr-2 h-4 w-4" />
            {t("actions.refresh", "Refresh")}
          </Button>
        </div>
      </CardHeader>
      <CardContent>
        <pre ref={box} className="max-h-[60vh] overflow-auto rounded-md bg-muted p-3 font-mono text-xs leading-5 whitespace-pre-wrap break-all">
          {text || t("logs.empty", "No log output yet.")}
        </pre>
      </CardContent>
    </Card>
  );
}

export default PostgresLogsPage;
