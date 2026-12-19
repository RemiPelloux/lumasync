import { useCallback, useEffect, useRef, useState } from "react";
import { StudioView } from "../App";
import { remoteStudio, type Command, type Snapshot } from "./commands";

const ACCESS = "lumasync.phone.key";
function readKey() {
  const fromLink = window.location.hash.slice(1);
  if (/^[0-9a-f]{64}$/.test(fromLink)) {
    localStorage.setItem(ACCESS, fromLink);
    history.replaceState(null, "", location.pathname);
  }
  return localStorage.getItem(ACCESS);
}

export function MobileApp() {
  const [token, setToken] = useState(readKey);
  const [state, setState] = useState<Snapshot | null>(null);
  const [failure, setFailure] = useState("");
  const [actionError, setActionError] = useState("");
  const [draftHost, setDraftHost] = useState<string | null>(null);
  const latestRead = useRef(0);
  const queue = useRef(Promise.resolve());
  useEffect(() => {
    const rescan = () => {
      if (/^#[0-9a-f]{64}$/.test(location.hash)) setToken(readKey());
    };
    window.addEventListener("hashchange", rescan);
    return () => window.removeEventListener("hashchange", rescan);
  }, []);
  const read = useCallback(async () => {
    if (!token) return;
    const version = ++latestRead.current;
    try {
      const reply = await fetch("/api/state", {headers:{Authorization:"Bearer " + token},cache:"no-store",signal:AbortSignal.timeout(6000)});
      if (!reply.ok) throw new Error(await reply.text());
      const snapshot: Snapshot = await reply.json();
      if (version === latestRead.current) { setState(snapshot); setFailure(""); }
    } catch (cause) {
      if (version === latestRead.current) setFailure(cause instanceof TypeError ? "PC injoignable. Vérifiez le Wi-Fi et ouvrez LumaSync sur le PC." : String(cause));
    }
  }, [token]);
  useEffect(() => {
    let ended = false;
    let timer = 0;
    async function poll() {
      await read();
      if (!ended) timer = window.setTimeout(poll, document.hidden ? 3000 : 500);
    }
    void poll();
    return () => { ended = true; clearTimeout(timer); };
  }, [read]);

  const send = (command: Command) => {
    queue.current = queue.current.then(async () => {
      setActionError("");
      try {
        const reply = await fetch("/api/action", {method:"POST",headers:{Authorization:"Bearer " + token,"Content-Type":"application/json"},body:JSON.stringify(command),signal:AbortSignal.timeout(55000)});
        if (!reply.ok) throw new Error(await reply.text());
        await read();
      } catch (cause) { setActionError(String(cause)); }
    });
    return queue.current;
  };
  if (!token || !state || failure) return <main className="mobile-wait panel"><h1>LumaSync</h1>
    <p role="status">{!token ? "Scannez le QR code dans Télécommande Wi-Fi sur le PC." : failure || "Connexion au PC…"}</p></main>;
  const studio = remoteStudio(state, send);
  studio.manualHost = draftHost ?? state.manualHost;
  studio.setManualHost = v => { if (typeof v === "string") setDraftHost(v); };
  studio.useManualBridge = () => { void send({name:"useManualBridge",value:studio.manualHost}); };
  return <StudioView studio={{...studio,error:actionError || studio.error}}/>;
}
