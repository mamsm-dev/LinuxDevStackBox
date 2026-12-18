import { useCallback, useEffect, useState } from "react";
import { safeInvoke } from "@/lib/tauri";
import { TAURI_COMMANDS } from "@/lib/commands";

export const DEV = TAURI_COMMANDS.devtools;

export interface DevService {
  id: string;
  name: string;
  installed: boolean;
  running: boolean;
  pid: number | null;
  port: number;
  web_url: string | null;
  version: string | null;
  install_hint: string;
}

export interface NodeApp {
  id: string;
  name: string;
  path: string;
  command: string;
  port: number | null;
  domain: string | null;
  running: boolean;
  pid: number | null;
  listening: boolean;
}

export interface NodeProject {
  name: string | null;
  package_manager: string;
  scripts: string[];
  suggested_command: string;
}

export interface NodeInfo {
  node: string | null;
  npm: string | null;
  node_path: string | null;
}

/** Poll a list-returning command. */
function usePolled<T>(command: string, intervalMs: number) {
  const [data, setData] = useState<T[]>([]);
  const [loaded, setLoaded] = useState(false);
  const refresh = useCallback(async () => {
    try {
      const next = await safeInvoke<T[]>(command, undefined, { fresh: true });
      if (next) setData(next);
    } catch {
      /* keep the last value */
    } finally {
      setLoaded(true);
    }
  }, [command]);
  useEffect(() => {
    void refresh();
    const id = window.setInterval(() => void refresh(), intervalMs);
    return () => window.clearInterval(id);
  }, [refresh, intervalMs]);
  return { data, loaded, refresh };
}

export const useDevServices = (intervalMs = 4000) => usePolled<DevService>(DEV.listServices, intervalMs);
export const useNodeApps = (intervalMs = 3000) => usePolled<NodeApp>(DEV.listNodeApps, intervalMs);
