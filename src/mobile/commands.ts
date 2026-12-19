import { DEFAULT_SETTINGS } from "../config/profiles";
import type { Studio } from "../hooks/useStudio";
import type { SyncSettings } from "../types";

export type Snapshot = { [K in keyof Studio as Studio[K] extends Function ? never : K]: Studio[K] };
export type Command = { name: string; value?: unknown; key?: string | number };

export async function runCommand(s: Studio, { name, key, value }: Command) {
  if (s.isBusy) throw new Error("Une commande est déjà en cours sur le PC.");
  switch (name) {
    case "start": if (s.ready && !s.isRunning) return s.start(); break;
    case "stop": if (s.connected) return s.stop(); break;
    case "refreshStatus": return s.refreshStatus();
  }
  if (s.isRunning) throw new Error("Arrêtez l’éclairage avant de modifier les réglages.");
  switch (name) {
    case "discover": return s.discover();
    case "connect": return s.connect();
    case "pair": return s.pair();
    case "loadBridgeData": return s.loadBridgeData();
    case "createAreaFromRoom": return s.createAreaFromRoom();
    case "setBridge": {
      const bridge = s.bridges.find(b => b.host === value);
      if (bridge) return s.setBridge(bridge);
      break;
    }
    case "setManualHost": if (typeof value === "string" && value.length <= 45) return s.setManualHost(value); break;
    case "useManualBridge": if (typeof value === "string") return s.useManualBridge(value); break;
    case "setRoomId": if (typeof value === "string") return s.setRoomId(value); break;
    case "chooseArea": {
      const area = s.areas.find(a => a.id === value);
      if (area) return s.chooseArea(area);
      break;
    }
    case "setMonitorIndex": if (typeof value === "number") return s.setMonitorIndex(value); break;
    case "applyMappingMode": if (value === "edges" || value === "corners") return s.applyMappingMode(value); break;
    case "assignZone": {
      const zone = s.zoneOptions.find(z => z.id === value);
      if (zone && typeof key === "number") return s.assignZone(key, zone.id);
      break;
    }
    case "applyProfile": if (value === "cinema" || value === "game" || value === "natural") return s.applyProfile(value); break;
    case "reset": return s.setSettings(DEFAULT_SETTINGS);
    case "updateSetting":
      if (typeof key === "string" && Object.hasOwn(DEFAULT_SETTINGS, key) &&
        typeof value === typeof DEFAULT_SETTINGS[key as keyof SyncSettings]) {
        return s.updateSetting(key as keyof SyncSettings, value as number | boolean);
      }
  }
  throw new Error("Cette commande est indisponible sur le PC.");
}

export function remoteStudio(state: Snapshot, send: (command: Command) => Promise<void>): Studio {
  return { ...state,
    start: () => send({name:"start"}), stop: () => send({name:"stop"}), refreshStatus: () => send({name:"refreshStatus"}),
    discover: () => send({name:"discover"}), connect: () => send({name:"connect"}), pair: () => send({name:"pair"}),
    loadBridgeData: () => send({name:"loadBridgeData"}), createAreaFromRoom: () => send({name:"createAreaFromRoom"}),
    setBridge: b => void send({name:"setBridge", value:b.host}),
    setManualHost: v => { if (typeof v === "string") void send({name:"setManualHost", value:v}); },
    useManualBridge: () => void send({name:"useManualBridge"}), setRoomId: value => void send({name:"setRoomId",value}),
    chooseArea: area => void send({name:"chooseArea",value:area.id}),
    setMonitorIndex: value => void send({name:"setMonitorIndex",value}),
    applyMappingMode: value => void send({name:"applyMappingMode",value}),
    assignZone: (key,value) => void send({name:"assignZone",key,value}),
    applyProfile: value => void send({name:"applyProfile",value}),
    setSettings: () => void send({name:"reset"}),
    updateSetting: (key,value) => void send({name:"updateSetting",key,value}),
    colorForZone: zone => {
      const lamp = [...state.assignments].reverse().find(a => a.zone === zone);
      return lamp ? state.status.colors[String(lamp.channelId)] ?? "#343B63" : "#242A49";
    },
  };
}
