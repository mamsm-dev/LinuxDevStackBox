import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { KeyRound, Plus, RefreshCw, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import {
  AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent,
  AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { useToast } from "@/hooks/use-toast";
import { safeInvoke } from "@/lib/tauri";
import { PG, usePostgresStatus, type PostgresRole } from "@/lib/postgres";
import { PostgresRequired } from "./required";

export function PostgresRolesPage() {
  const { t } = useTranslation();
  const { toast } = useToast();
  const { status, busy, toggle } = usePostgresStatus();
  const [rows, setRows] = useState<PostgresRole[]>([]);
  const [loading, setLoading] = useState(false);
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const [createDb, setCreateDb] = useState(true);
  const [superuser, setSuperuser] = useState(false);
  const [passwordTarget, setPasswordTarget] = useState<string | null>(null);
  const [newPassword, setNewPassword] = useState("");
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const running = status.running;

  const fail = (err: unknown) => toast({ title: "PostgreSQL", description: String(err), variant: "destructive" });

  const load = useCallback(async () => {
    if (!running) { setRows([]); return; }
    setLoading(true);
    try {
      setRows((await safeInvoke<PostgresRole[]>(PG.listRoles, undefined, { fresh: true })) ?? []);
    } catch (err) {
      toast({ title: "PostgreSQL", description: String(err), variant: "destructive" });
    } finally {
      setLoading(false);
    }
  }, [running, toast]);

  useEffect(() => { void load(); }, [load]);

  const create = async () => {
    try {
      await safeInvoke(PG.createRole, { name, password, superuser, createDb });
      setCreating(false); setName(""); setPassword(""); setSuperuser(false); setCreateDb(true);
      await load();
    } catch (err) { fail(err); }
  };

  const changePassword = async () => {
    if (!passwordTarget) return;
    try {
      await safeInvoke(PG.setRolePassword, { name: passwordTarget, password: newPassword });
      setPasswordTarget(null); setNewPassword("");
      await load();
    } catch (err) { fail(err); }
  };

  const drop = async () => {
    if (!dropTarget) return;
    try {
      await safeInvoke(PG.dropRole, { name: dropTarget });
      setDropTarget(null);
      await load();
    } catch (err) { fail(err); setDropTarget(null); }
  };

  return (
    <div className="space-y-4">
      <PostgresRequired running={running} busy={busy} onStart={() => void toggle()} />
      <Card>
        <CardHeader className="flex flex-row items-center justify-between space-y-0">
          <CardTitle className="text-base">{t("navigation.postgresRoles", "Roles")}</CardTitle>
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
          <p className="mb-3 text-xs text-muted-foreground">
            {t("postgres.trustNote", "Connections from this computer are trusted, so passwords are only checked if you change pg_hba.conf. Set one anyway if your application sends it.")}
          </p>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>{t("common.name", "Name")}</TableHead>
                <TableHead>{t("postgres.attributes", "Attributes")}</TableHead>
                <TableHead>{t("users.password", "Password")}</TableHead>
                <TableHead className="w-24" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((r) => (
                <TableRow key={r.name}>
                  <TableCell className="font-mono">{r.name}</TableCell>
                  <TableCell className="space-x-1">
                    {r.superuser && <Badge>superuser</Badge>}
                    {r.create_db && <Badge variant="secondary">createdb</Badge>}
                    {!r.can_login && <Badge variant="outline">nologin</Badge>}
                  </TableCell>
                  <TableCell>{r.has_password ? t("common.yes", "Yes") : t("common.no", "No")}</TableCell>
                  <TableCell className="flex justify-end gap-1">
                    <Button size="icon" variant="ghost" title={t("users.setPassword", "Set password")} onClick={() => setPasswordTarget(r.name)}><KeyRound className="h-4 w-4" /></Button>
                    <Button size="icon" variant="ghost" title={t("actions.delete", "Delete")} disabled={r.name === "postgres"} onClick={() => setDropTarget(r.name)}><Trash2 className="h-4 w-4" /></Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Dialog open={creating} onOpenChange={setCreating}>
        <DialogContent>
          <DialogHeader><DialogTitle>{t("postgres.createRole", "Create role")}</DialogTitle></DialogHeader>
          <div className="space-y-3">
            <div className="space-y-1"><Label htmlFor="pg-role">{t("common.name", "Name")}</Label><Input id="pg-role" value={name} onChange={(e) => setName(e.target.value)} autoFocus /></div>
            <div className="space-y-1"><Label htmlFor="pg-pass">{t("users.password", "Password")}</Label><Input id="pg-pass" type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="new-password" /></div>
            <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={createDb} onChange={(e) => setCreateDb(e.target.checked)} />{t("postgres.canCreateDb", "Can create databases")}</label>
            <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={superuser} onChange={(e) => setSuperuser(e.target.checked)} />{t("postgres.superuser", "Superuser")}</label>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setCreating(false)}>{t("actions.cancel", "Cancel")}</Button>
            <Button onClick={() => void create()} disabled={!name.trim()}>{t("databases.create", "Create")}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={passwordTarget !== null} onOpenChange={(open) => !open && setPasswordTarget(null)}>
        <DialogContent>
          <DialogHeader><DialogTitle>{t("users.setPassword", "Set password")}: {passwordTarget}</DialogTitle></DialogHeader>
          <div className="space-y-1">
            <Label htmlFor="pg-newpass">{t("users.newPassword", "New password (empty removes it)")}</Label>
            <Input id="pg-newpass" type="password" value={newPassword} onChange={(e) => setNewPassword(e.target.value)} autoComplete="new-password" />
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setPasswordTarget(null)}>{t("actions.cancel", "Cancel")}</Button>
            <Button onClick={() => void changePassword()}>{t("actions.save", "Save")}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <AlertDialog open={dropTarget !== null} onOpenChange={(open) => !open && setDropTarget(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("postgres.dropRole", "Drop role")}</AlertDialogTitle>
            <AlertDialogDescription>{t("postgres.dropRoleWarning", "Drop “{{name}}”? A role that still owns databases cannot be dropped.", { name: dropTarget })}</AlertDialogDescription>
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

export default PostgresRolesPage;
