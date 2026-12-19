import { useEffect, useRef } from "react";
import { QRCodeSVG } from "qrcode.react";
import { Smartphone, X } from "lucide-react";
import { Button } from "../components";
import type { useMobileHost } from "./useMobileHost";

export function MobilePairing({ host, close }: {host:ReturnType<typeof useMobileHost>; close:()=>void}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => { dialog.current?.showModal(); }, []);
  return <dialog ref={dialog} className="diagnostics-dialog mobile-pairing" aria-labelledby="phone-title" onClose={close} onCancel={close}>
    <header className="diagnostics-heading"><h2 id="phone-title">Télécommande Wi-Fi</h2>
      <Button variant="ghost" className="icon-button" icon={<X size={18}/>} aria-label="Fermer" onClick={close}/></header>
    <div className="mobile-pairing__body">
      <p>{host.link ? "Sur le même Wi-Fi, scannez ce code avec l’appareil photo du téléphone." : "Pilotez l’éclairage depuis votre téléphone sur le même Wi-Fi. Laissez LumaSync ouvert sur ce PC."}</p>
      {host.link && <><QRCodeSVG value={host.link} size={216} marginSize={4} title="Scanner pour ouvrir LumaSync"/>
        <details><summary>Afficher le lien de connexion</summary><code>{host.link}</code></details></>}
      {host.error && <p role="alert">{host.error}</p>}
      <Button variant={host.enabled ? "secondary":"primary"} icon={<Smartphone size={17}/>} onClick={host.enabled ? () => void host.disable() : host.enable}>
        {host.enabled ? "Désactiver la télécommande" : "Activer la télécommande"}
      </Button>
    </div>
  </dialog>;
}
