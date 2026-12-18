import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Plus, RefreshCw, Trash2, HardDriveDownload } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import {
  AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent,
  AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { useToast } from "@/hooks/use-toast";
import { safeInvoke } from "@/lib/tauri";
import { PG, formatBytes, usePostgresStatus, type PostgresDatabase, type PostgresRole } from "@/lib/postgres";
import { PostgresRequired } from "./required";

export function PostgresDatabasesPage() {
  const { t } = useTranslation();
  const { toast } = useToast();
  const { status, busy, toggle } = usePostgresStatus();
  const [rows, setRows] = useState<PostgresDatabase[]>([]);
  const [roles, setRoles] = useState<PostgresRole[]>([]);
  const [loading, setLoading] = useState(false);
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const [owner, setOwner] = useState("");
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const running = status.running;

  const load = useCallback(async () => {
    if (!running) { setRows([]); return; }
    setLoading(true);
    try {
      setRows((await safeInvoke<PostgresDatabase[]>(PG.listDatabases, undefined, { fresh: true })) ?? []);
      setRoles((await safeInvoke<PostgresRole[]>(PG.listRoles, undefined, { fresh: true })) ?? []);
    } catch (err) {
      toast({ title: "PostgreSQL", description: String(err), variant: "destructive" });
    } finally {
      setLoading(false);
    }
  }, [running, toast]);

  useEffect(() => { void load(); }, [load]);

  const fail = (err: unknown) => toast({ title: "PostgreSQL", description: String(err), variant: "destructive" });

  const create = async () => {
    try {
      await safeInvoke(PG.createDatabase, { name, owner: owner || null });
      setCreating(false); setName(""); setOwner("");
      await load();
    } catch (err) { fail(err); }
  };

  const drop = async () => {
    if (!dropTarget) return;
    try {
      await safeInvoke(PG.dropDatabase, { name: dropTarget });
      setDropTarget(null);
      await load();
    } catch (err) { fail(err); setDropTarget(null); }
  };

  const backup = async (database: string) => {
    try {
      const message = await safeInvoke<string>(PG.backup, { database });
      toast({ title: t("databases.backupCreated", "Backup created"), description: message ?? "" });
    } catch (err) { fail(err); }
  };

  return (
    <div className="space-y-4">
      <PostgresRequired running={running} busy={busy} onStart={() => void toggle()} />
      <Card>
        <CardHeader className="flex flex-row items-center justify-between space-y-0">
          <CardTitle className="text-base">{t("navigation.databases", "Databases")}</CardTitle>
          <div className="flex gap-2">
            <Button size="sm" variant="outline" onClick={() => void load()} disabled={!running || loading}>
              <RefreshCw className="mr-2 h-4 w-4" />{t("actions.refresh", "Refresh")}
            </Button>
            <Button size="sm" onClick={() => setCreating(true)} disabled={!running}>
              <Plus className="mr-2 h-4 w-4" />{t("databases.create", "Create")}
            </Button>
          </div>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>{t("common.name", "Name")}</TableHead>
                <TableHead>{t("postgres.owner", "Owner")}</TableHead>
                <TableHead className="text-right">{t("databases.tables", "Tables")}</TableHead>
                <TableHead className="text-right">{t("databases.views", "Views")}</TableHead>
                <TableHead className="text-right">{t("databases.size", "Size")}</TableHead>
                <TableHead className="w-24" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.length === 0 && (
                <TableRow><TableCell colSpan={6} className="text-center text-muted-foreground">{running ? t("databases.none", "No databases yet.") : "-"}</TableCell></TableRow>
              )}
              {rows.map((d) => (
                <TableRow key={d.name}>
                  <TableCell className="font-mono">{d.name}</TableCell>
                  <TableCell>{d.owner}</TableCell>
                  <TableCell className="text-right">{d.table_count}</TableCell>
                  <TableCell className="text-right">{d.view_count}</TableCell>
                  <TableCell className="text-right">{formatBytes(d.size_bytes)}</TableCell>
                  <TableCell className="flex justify-end gap-1">
                    <Button size="icon" variant="ghost" title={t("actions.backup", "Backup")} onClick={() => void backup(d.name)}><HardDriveDownload className="h-4 w-4" /></Button>
                    <Button size="icon" variant="ghost" title={t("actions.delete", "Delete")} onClick={() => setDropTarget(d.name)}><Trash2 className="h-4 w-4" /></Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Dialog open={creating} onOpenChange={setCreating}>
        <DialogContent>
          <DialogHeader><DialogTitle>{t("databases.createTitle", "Create database")}</DialogTitle></DialogHeader>
          <div className="space-y-3">
            <div className="space-y-1">
              <Label htmlFor="pg-db-name">{t("common.name", "Name")}</Label>
              <Input id="pg-db-name" value={name} onChange={(e) => setName(e.target.value)} placeholder="my_app" autoFocus />
            </div>
            <div className="space-y-1">
              <Label htmlFor="pg-db-owner">{t("postgres.owner", "Owner")}</Label>
              <select id="pg-db-owner" value={owner} onChange={(e) => setOwner(e.target.value)} className="h-9 w-full rounded-md border border-input bg-background px-3 text-sm">
                <option value="">postgres</option>
                {roles.filter((r) => r.name !== "postgres").map((r) => <option key={r.name} value={r.name}>{r.name}</option>)}
              </select>
            </div>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setCreating(false)}>{t("actions.cancel", "Cancel")}</Button>
            <Button onClick={() => void create()} disabled={!name.trim()}>{t("databases.create", "Create")}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <AlertDialog open={dropTarget !== null} onOpenChange={(open) => !open && setDropTarget(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("databases.dropTitle", "Drop database")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("postgres.dropWarning", "This permanently deletes “{{name}}” and disconnects its sessions. Back it up first if you need it.", { name: dropTarget })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("actions.cancel", "Cancel")}</AlertDialogCancel>
            <AlertDialogAction onClick={() => void drop()}>{t("actions.delete", "Delete")}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

export default PostgresDatabasesPage;
