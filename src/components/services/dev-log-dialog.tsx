import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { safeInvoke } from "@/lib/tauri";
import { DEV } from "@/lib/devtools";

/** Live tail of a managed process log (`redis`, `mongodb`, `mailpit`, `node-<id>`). */
export function DevLogDialog({ logKey, onClose, title }: { logKey: string | null; onClose: () => void; title?: string }) {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const box = useRef<HTMLPreElement>(null);

  const load = useCallback(async () => {
    if (!logKey) return;
    try {
      setText((await safeInvoke<string>(DEV.log, { key: logKey, lines: 500 }, { fresh: true })) ?? "");
    } catch (err) {
      setText(String(err));
    }
  }, [logKey]);

  useEffect(() => {
    if (!logKey) return;
    void load();
    const id = window.setInterval(() => void load(), 1500);
    return () => window.clearInterval(id);
  }, [logKey, load]);

  useEffect(() => {
    if (box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [text]);

  const clear = async () => {
    if (!logKey) return;
    await safeInvoke(DEV.clearLog, { key: logKey });
    setText("");
  };

  return (
    <Dialog open={logKey !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="max-w-3xl">
        <DialogHeader><DialogTitle>{title ?? logKey}</DialogTitle></DialogHeader>
        <pre ref={box} className="max-h-[60vh] min-h-48 overflow-auto rounded-md bg-muted p-3 font-mono text-xs leading-5 whitespace-pre-wrap break-all">
          {text || t("logs.empty", "No log output yet.")}
        </pre>
        <DialogFooter>
          <Button variant="outline" onClick={() => void clear()}>{t("actions.clear", "Clear")}</Button>
          <Button onClick={onClose}>{t("actions.close", "Close")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
