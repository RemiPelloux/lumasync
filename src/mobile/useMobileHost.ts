import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Studio } from "../hooks/useStudio";
import { runCommand, type Command } from "./commands";

const KEY = "lumasync.mobile.access.v1";
export function useMobileHost(studio: Studio) {
  const [token, setToken] = useState(() => localStorage.getItem(KEY) ?? "");
  const [url, setUrl] = useState("");
  const [error, setError] = useState("");
  const latest = useRef(studio);
  latest.current = studio;

  useEffect(() => {
    if (!token || !("__TAURI_INTERNALS__" in window)) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    async function enable() {
      try {
        const off = await listen<{id:number; command:Command}>("mobile-command", async ({payload}) => {
          if (disposed) return;
          let error: string | null = null;
          try { await runCommand(latest.current, payload.command); }
          catch (cause) { error = String(cause); }
          await invoke("mobile_reply", {id:payload.id,error});
        });
        if (disposed) { off(); return; }
        unlisten = off;
        const address = await invoke<string>("mobile_enable",{token});
        if (!disposed) { setUrl(address); setError(""); }
      } catch (cause) { if (!disposed) setError(String(cause)); }
    }
    void enable();
    return () => { disposed = true; unlisten?.(); };
  }, [token]);

  useEffect(() => {
    if (url) {
      // JSON omits the UI callbacks. The state contains no bridge credentials.
      void invoke("mobile_publish", {snapshot:JSON.parse(JSON.stringify(studio))})
        .catch(cause => setError(String(cause)));
    }
  }, [url, studio]);

  const enable = () => {
    const bytes = crypto.getRandomValues(new Uint8Array(32));
    const next = Array.from(bytes, b => b.toString(16).padStart(2,"0")).join("");
    localStorage.setItem(KEY, next);
    setToken(next);
  };
  const disable = async () => {
    try {
      await invoke("mobile_disable");
      localStorage.removeItem(KEY);
      setToken(""); setUrl(""); setError("");
    } catch (cause) { setError(String(cause)); }
  };
  return { link: url && token ? url + "#" + token : "", enabled: !!token, error, enable, disable };
}
