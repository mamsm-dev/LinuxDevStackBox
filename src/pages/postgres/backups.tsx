import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { FolderOpen, HardDriveDownload, RefreshCw, Trash2, Upload } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { useToast } from "@/hooks/use-toast";
import { safeInvoke } from "@/lib/tauri";
import { TAURI_COMMANDS } from "@/lib/commands";
import { PG, formatBytes, usePostgresStatus, type PostgresBackup } from "@/lib/postgres";
import { PostgresRequired } from "./required";

export function PostgresBackupsPage() {
  const { t } = useTranslation();
  const { toast } = useToast();
  const { status, busy, toggle } = usePostgresStatus();
  const [rows, setRows] = useState<PostgresBackup[]>([]);
  const [working, setWorking] = useState(false);
  const [target, setTarget] = useState("");
  const running = status.running;

  const fail = (err: unknown) => toast({ title: "PostgreSQL", description: String(err), variant: "destructive" });

  const load = useCallback(async () => {
    try {
      setRows((await safeInvoke<PostgresBackup[]>(PG.listBackups, undefined, { fresh: true })) ?? []);
    } catch (err) { fail(err); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => { void load(); }, [load]);

  const backupAll = async () => {
    setWorking(true);
    try {
      const message = await safeInvoke<string>(PG.backup, { database: null });
      toast({ title: t("databases.backupCreated", "Backup created"), description: message ?? "" });
      await load();
    } catch (err) { fail(err); } finally { setWorking(false); }
  };

  const restoreFromFile = async (path: string) => {
    setWorking(true);
    try {
      const message = await safeInvoke<string>(PG.restore, { path, database: target.trim() || null });
      toast({ title: t("databases.restored", "Restore completed"), description: message ?? "" });
    } catch (err) { fail(err); } finally { setWorking(false); }
  };

  const pickAndRestore = async () => {
    try {
      const path = await safeInvoke<string | null>(TAURI_COMMANDS.services.pickSqlRestoreFile);
      if (path) await restoreFromFile(path);
    } catch (err) { fail(err); }
  };

  const remove = async (name: string) => {
    try {
      await safeInvoke(PG.deleteBackup, { name });
      await load();
    } catch (err) { fail(err); }
  };

  return (
    <div className="space-y-4">
      <PostgresRequired running={running} busy={busy} onStart={() => void toggle()} />
      <Card>
        <CardHeader>
          <CardTitle className="text-base">{t("postgres.backupRestore", "Backup & restore")}</CardTitle>
          <CardDescription>
            {t("postgres.backupDesc", "Plain SQL dumps made with pg_dump. A single-database backup also contains CREATE DATABASE, so it restores by itself.")}
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex flex-wrap items-end gap-3">
            <Button size="sm" onClick={() => void backupAll()} disabled={!running || working}>
              <HardDriveDownload className="mr-2 h-4 w-4" />{t("postgres.backupAll", "Back up all databases")}
            </Button>
            <div className="space-y-1">
              <Label htmlFor="pg-restore-target" className="text-xs">{t("postgres.restoreTarget", "Restore into database (optional)")}</Label>
              <Input id="pg-restore-target" className="h-9 w-56" value={target} onChange={(e) => setTarget(e.target.value)} placeholder="my_app" />
            </div>
            <Button size="sm" variant="outline" onClick={() => void pickAndRestore()} disabled={!running || working}>
              <Upload className="mr-2 h-4 w-4" />{t("postgres.restoreFile", "Restore from .sql file")}
            </Button>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex flex-row items-center justify-between space-y-0">
          <CardTitle className="text-base">{t("postgres.savedBackups", "Saved backups")}</CardTitle>
          <Button size="sm" variant="outline" onClick={() => void load()}><RefreshCw className="mr-2 h-4 w-4" />{t("actions.refresh", "Refresh")}</Button>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>{t("common.name", "Name")}</TableHead>
                <TableHead className="text-right">{t("databases.size", "Size")}</TableHead>
                <TableHead>{t("common.date", "Date")}</TableHead>
                <TableHead className="w-24" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.length === 0 && <TableRow><TableCell colSpan={4} className="text-center text-muted-foreground">{t("postgres.noBackups", "No backups yet.")}</TableCell></TableRow>}
              {rows.map((b) => (
                <TableRow key={b.name}>
                  <TableCell className="font-mono text-xs">{b.name}</TableCell>
                  <TableCell className="text-right">{formatBytes(b.size_bytes)}</TableCell>
                  <TableCell>{b.modified ? new Date(b.modified * 1000).toLocaleString() : "-"}</TableCell>
                  <TableCell className="flex justify-end gap-1">
                    <Button size="icon" variant="ghost" title={t("postgres.restoreThis", "Restore")} disabled={!running || working} onClick={() => void restoreBackup(b.name)}><FolderOpen className="h-4 w-4" /></Button>
                    <Button size="icon" variant="ghost" title={t("actions.delete", "Delete")} onClick={() => void remove(b.name)}><Trash2 className="h-4 w-4" /></Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );

  async function restoreBackup(name: string) {
    // Backups live in the app's data directory; the backend resolves the name.
    if (!window.confirm(t("postgres.restoreConfirm", "Restore {{name}}? Objects in the dump replace existing ones.", { name }))) return;
    await restoreFromFile(`~backup:${name}`);
  }
}

export default PostgresBackupsPage;
