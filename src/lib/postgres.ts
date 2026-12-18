import { useCallback, useEffect, useState } from "react";
import { safeInvoke } from "@/lib/tauri";
import { TAURI_COMMANDS } from "@/lib/commands";
import { mapRawStatus, type RawServiceStatus, type ServiceStatus } from "@/types/services";
import { useToast } from "@/hooks/use-toast";

export const PG = TAURI_COMMANDS.postgres;

export interface PostgresDatabase {
  name: string;
  owner: string;
  table_count: number;
  view_count: number;
  size_bytes: number;
}
export interface PostgresRole {
  name: string;
  can_login: boolean;
  superuser: boolean;
  create_db: boolean;
  has_password: boolean;
}
export interface PostgresBackup {
  name: string;
  size_bytes: number;
  modified: number;
}
export interface PgAdminStatus {
  installed: boolean;
  running: boolean;
  installing: boolean;
  port: number;
  url: string;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 / 1024).toFixed(1)} MiB`;
  return `${(bytes / 1024 ** 3).toFixed(2)} GiB`;
}

export function postgresConnectionString(port: number, database = "postgres"): string {
  return `postgresql://postgres@127.0.0.1:${port}/${database}`;
}

const STOPPED: ServiceStatus = { state: "stopped", running: false };

/** Polls PostgreSQL's own status; independent from the Apache/MySQL/PHP provider. */
export function usePostgresStatus(intervalMs = 4000) {
  const { toast } = useToast();
  const [raw, setRaw] = useState<ServiceStatus>(STOPPED);
  const [pending, setPending] = useState<"starting" | "stopping" | null>(null);

  const refresh = useCallback(async () => {
    try {
      const next = await safeInvoke<RawServiceStatus>(PG.status, undefined, { fresh: true });
      if (next) setRaw(mapRawStatus(next));
    } catch {
      /* keep the last known status */
    }
  }, []);

  useEffect(() => {
    void refresh();
    const id = window.setInterval(() => void refresh(), intervalMs);
    return () => window.clearInterval(id);
  }, [refresh, intervalMs]);

  const toggle = useCallback(async () => {
    setPending(raw.running ? "stopping" : "starting");
    try {
      await safeInvoke(PG.toggle);
    } catch (err) {
      toast({ title: "PostgreSQL", description: String(err), variant: "destructive" });
    } finally {
      setPending(null);
      await refresh();
    }
  }, [raw.running, refresh, toast]);

  const status: ServiceStatus = pending ? { ...raw, state: pending } : raw;
  return { status, busy: pending !== null, toggle, refresh };
}
