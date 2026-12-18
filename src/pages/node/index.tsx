import { useState } from "react";
import { useTranslation } from "react-i18next";
import { motion } from "framer-motion";
import { FileText, FolderOpen, Globe, Hexagon, Pencil, Play, Plus, Square, Trash2, ExternalLink } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import {
  AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent,
  AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { StatusBadge } from "@/components/services/status-badge";
import { DevLogDialog } from "@/components/services/dev-log-dialog";
import { useToast } from "@/hooks/use-toast";
import { openExternalUrl, safeInvoke } from "@/lib/tauri";
import { DEV, useNodeApps, type NodeApp, type NodeInfo, type NodeProject } from "@/lib/devtools";
import { useEffect } from "react";

interface Draft {
  id: string | null;
  name: string;
  path: string;
  command: string;
  port: string;
}
const EMPTY: Draft = { id: null, name: "", path: "", command: "", port: "3000" };

export function NodePage() {
  const { t } = useTranslation();
  const { toast } = useToast();
  const { data: apps, refresh } = useNodeApps();
  const [info, setInfo] = useState<NodeInfo | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [scripts, setScripts] = useState<string[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [logApp, setLogApp] = useState<NodeApp | null>(null);
  const [removeApp, setRemoveApp] = useState<NodeApp | null>(null);
  const [domainApp, setDomainApp] = useState<NodeApp | null>(null);
  const [domain, setDomain] = useState("");

  useEffect(() => {
    void safeInvoke<NodeInfo>(DEV.nodeInfo).then((v) => setInfo(v)).catch(() => undefined);
  }, []);

  const fail = (err: unknown, title = "Node.js") => toast({ title, description: String(err), variant: "destructive" });

  const browse = async () => {
    try {
      const path = await safeInvoke<string | null>(DEV.pickFolder);
      if (path) await choosePath(path);
    } catch (err) { fail(err); }
  };

  const choosePath = async (path: string) => {
    setDraft((d) => (d ? { ...d, path } : d));
    try {
      const project = await safeInvoke<NodeProject>(DEV.detectNodeProject, { path });
      if (!project) return;
      setScripts(project.scripts);
      setDraft((d) =>
        d
          ? {
              ...d,
              path,
              name: d.name || project.name || path.split("/").filter(Boolean).pop() || "",
              command: d.command || project.suggested_command,
            }
          : d,
      );
    } catch {
      /* typed paths may be incomplete while editing */
    }
  };

  const save = async () => {
    if (!draft) return;
    try {
      await safeInvoke(DEV.saveNodeApp, {
        id: draft.id,
        name: draft.name,
        path: draft.path,
        command: draft.command,
        port: draft.port.trim() ? Number(draft.port) : null,
      });
      setDraft(null);
      await refresh();
    } catch (err) { fail(err); }
  };

  const toggle = async (app: NodeApp) => {
    setBusy(app.id);
    try {
      await safeInvoke(app.running ? DEV.stopNodeApp : DEV.startNodeApp, { id: app.id });
    } catch (err) { fail(err, app.name); }
    finally { setBusy(null); await refresh(); }
  };

  const remove = async () => {
    if (!removeApp) return;
    try {
      await safeInvoke(DEV.removeNodeApp, { id: removeApp.id });
    } catch (err) { fail(err); }
    setRemoveApp(null);
    await refresh();
  };

  const applyDomain = async (value: string | null) => {
    if (!domainApp) return;
    try {
      await safeInvoke(DEV.setNodeAppDomain, { id: domainApp.id, domain: value, https: true });
      setDomainApp(null);
      await refresh();
    } catch (err) { fail(err, "Domain"); }
  };

  const openApp = (app: NodeApp) => {
    const url = app.domain ? `https://${app.domain}:8443/` : `http://127.0.0.1:${app.port}/`;
    void openExternalUrl(url);
  };

  return (
    <motion.div initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.2 }} className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="flex items-center gap-2 text-2xl font-semibold"><Hexagon className="h-6 w-6 text-primary" />Node.js</h1>
          <p className="text-sm text-muted-foreground">
            {info?.node
              ? `Node ${info.node}${info.npm ? ` · npm ${info.npm}` : ""}`
              : t("node.notFound", "Node.js was not found. Install it (or nvm/fnm/volta) to run apps from here.")}
          </p>
        </div>
        <Button onClick={() => { setScripts([]); setDraft({ ...EMPTY }); }}>
          <Plus className="mr-2 h-4 w-4" />{t("node.add", "Add app")}
        </Button>
      </div>

      {apps.length === 0 && (
        <Card>
          <CardContent className="py-8 text-center text-sm text-muted-foreground">
            {t("node.empty", "No Node.js apps yet. Add a project folder and the command that starts it (for example npm run dev). The app gets a PORT variable, a live log, and optionally a .test domain served through Apache.")}
          </CardContent>
        </Card>
      )}

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        {apps.map((app) => (
          <Card key={app.id}>
            <CardHeader className="pb-3">
              <div className="flex items-center justify-between gap-2">
                <CardTitle className="truncate text-base">{app.name}</CardTitle>
                <StatusBadge running={app.running} state={busy === app.id ? (app.running ? "stopping" : "starting") : app.running ? "running" : "stopped"} />
              </div>
              <CardDescription className="truncate font-mono text-xs" title={app.path}>{app.path}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              <dl className="grid grid-cols-2 gap-2 text-sm">
                <div className="col-span-2"><dt className="text-muted-foreground">{t("node.command", "Command")}</dt><dd className="truncate font-mono text-xs" title={app.command}>{app.command}</dd></div>
                <div><dt className="text-muted-foreground">{t("common.port", "Port")}</dt><dd className="font-mono">{app.port ?? "-"}{app.running && app.port && !app.listening ? " …" : ""}</dd></div>
                <div><dt className="text-muted-foreground">{t("node.domain", "Domain")}</dt><dd className="truncate font-mono text-xs">{app.domain ?? "-"}</dd></div>
              </dl>
              <div className="flex flex-wrap gap-2">
                <Button size="sm" variant={app.running ? "destructive" : "default"} disabled={busy === app.id} onClick={() => void toggle(app)}>
                  {app.running ? <Square className="mr-2 h-4 w-4" /> : <Play className="mr-2 h-4 w-4" />}
                  {app.running ? t("actions.stop", "Stop") : t("actions.start", "Start")}
                </Button>
                {app.port && app.running && (
                  <Button size="sm" variant="outline" onClick={() => openApp(app)}><ExternalLink className="mr-2 h-4 w-4" />{t("actions.open", "Open")}</Button>
                )}
                <Button size="sm" variant="outline" onClick={() => setLogApp(app)}><FileText className="mr-2 h-4 w-4" />{t("navigation.logs", "Logs")}</Button>
                <Button size="sm" variant="ghost" title={t("node.domain", "Domain")} disabled={!app.port} onClick={() => { setDomain(app.domain ?? ""); setDomainApp(app); }}><Globe className="h-4 w-4" /></Button>
                <Button size="sm" variant="ghost" title={t("actions.edit", "Edit")} disabled={app.running}
                  onClick={() => { setScripts([]); setDraft({ id: app.id, name: app.name, path: app.path, command: app.command, port: app.port ? String(app.port) : "" }); }}>
                  <Pencil className="h-4 w-4" />
                </Button>
                <Button size="sm" variant="ghost" title={t("actions.delete", "Delete")} onClick={() => setRemoveApp(app)}><Trash2 className="h-4 w-4" /></Button>
              </div>
            </CardContent>
          </Card>
        ))}
      </div>

      <Dialog open={draft !== null} onOpenChange={(open) => !open && setDraft(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{draft?.id ? t("node.edit", "Edit app") : t("node.add", "Add app")}</DialogTitle>
            <DialogDescription>{t("node.dialogHint", "Commands run in your login shell inside the project folder, so nvm, fnm and volta work like in a terminal.")}</DialogDescription>
          </DialogHeader>
          {draft && (
            <div className="space-y-3">
              <div className="space-y-1">
                <Label htmlFor="na-path">{t("node.folder", "Project folder")}</Label>
                <div className="flex gap-2">
                  <Input id="na-path" value={draft.path} onChange={(e) => setDraft({ ...draft, path: e.target.value })} onBlur={() => draft.path && void choosePath(draft.path)} placeholder="/home/me/projects/api" />
                  <Button type="button" variant="outline" onClick={() => void browse()}><FolderOpen className="h-4 w-4" /></Button>
                </div>
              </div>
              <div className="space-y-1"><Label htmlFor="na-name">{t("common.name", "Name")}</Label><Input id="na-name" value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} /></div>
              <div className="space-y-1">
                <Label htmlFor="na-cmd">{t("node.command", "Command")}</Label>
                <Input id="na-cmd" value={draft.command} onChange={(e) => setDraft({ ...draft, command: e.target.value })} placeholder="npm run dev" className="font-mono" />
                {scripts.length > 0 && (
                  <div className="flex flex-wrap gap-1 pt-1">
                    {scripts.map((s) => (
                      <button key={s} type="button" className="rounded border px-2 py-0.5 font-mono text-xs hover:bg-muted" onClick={() => setDraft({ ...draft, command: `npm run ${s}` })}>{s}</button>
                    ))}
                  </div>
                )}
              </div>
              <div className="space-y-1">
                <Label htmlFor="na-port">{t("common.port", "Port")}</Label>
                <Input id="na-port" inputMode="numeric" value={draft.port} onChange={(e) => setDraft({ ...draft, port: e.target.value.replace(/\D/g, "") })} placeholder="3000" />
                <p className="text-xs text-muted-foreground">{t("node.portHint", "Passed to the app as the PORT environment variable. Apps that ignore PORT must listen on this port themselves.")}</p>
              </div>
            </div>
          )}
          <DialogFooter>
            <Button variant="outline" onClick={() => setDraft(null)}>{t("actions.cancel", "Cancel")}</Button>
            <Button onClick={() => void save()} disabled={!draft?.name.trim() || !draft?.path.trim() || !draft?.command.trim()}>{t("actions.save", "Save")}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={domainApp !== null} onOpenChange={(open) => !open && setDomainApp(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("node.domainTitle", "Local domain")}: {domainApp?.name}</DialogTitle>
            <DialogDescription>{t("node.domainHint", "Apache serves this name (with local HTTPS) and proxies it, including WebSockets, to the app's port. Apache must be running.")}</DialogDescription>
          </DialogHeader>
          <Input value={domain} onChange={(e) => setDomain(e.target.value)} placeholder="api.test" className="font-mono" />
          <DialogFooter>
            {domainApp?.domain && <Button variant="outline" onClick={() => void applyDomain(null)}>{t("actions.remove", "Remove")}</Button>}
            <Button variant="outline" onClick={() => setDomainApp(null)}>{t("actions.cancel", "Cancel")}</Button>
            <Button onClick={() => void applyDomain(domain.trim())} disabled={!domain.trim()}>{t("actions.save", "Save")}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <AlertDialog open={removeApp !== null} onOpenChange={(open) => !open && setRemoveApp(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("node.remove", "Remove app")}</AlertDialogTitle>
            <AlertDialogDescription>{t("node.removeHint", "“{{name}}” is stopped and removed from the list, together with its domain. Project files are not touched.", { name: removeApp?.name })}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("actions.cancel", "Cancel")}</AlertDialogCancel>
            <AlertDialogAction onClick={() => void remove()}>{t("actions.delete", "Delete")}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <DevLogDialog logKey={logApp ? `node-${logApp.id}` : null} title={logApp?.name} onClose={() => setLogApp(null)} />
    </motion.div>
  );
}

export default NodePage;
