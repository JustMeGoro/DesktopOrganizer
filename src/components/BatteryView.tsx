import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Battery, BatteryCharging, Plug } from "lucide-react";
import { BatteryStat, PanelConfig } from "../types";
import { usePanelActive } from "../hooks/usePanelActive";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

export const BatteryView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [battery, setBattery] = useState<BatteryStat | null>(null);
  const isActive = usePanelActive();

  useEffect(() => {
    if (!isActive) return;
    const load = () => {
      invoke<BatteryStat>("get_battery_stat").then(setBattery).catch(() => {});
    };
    load();
    const id = setInterval(load, 30000);
    return () => clearInterval(id);
  }, [isActive]);

  const pct = battery?.percent ?? 100;
  const color =
    pct <= 20 ? "#f87171" : battery?.charging ? "#34d399" : "#60a5fa";

  const remainingText = (() => {
    if (!battery) return "Načítám...";
    if (!battery.present) return "Napájeno ze sítě (bez baterie)";
    if (battery.charging) return "Připojeno k nabíječce";
    if (battery.remainingMinutes) {
      const h = Math.floor(battery.remainingMinutes / 60);
      const m = battery.remainingMinutes % 60;
      return h > 0 ? `Zbývá cca ${h} h ${m} min` : `Zbývá cca ${m} min`;
    }
    return "Běží na baterii";
  })();

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
    >
      <div className="panel-body" style={{ display: "flex", flexDirection: "column", justifyContent: "center", gap: 8 }}>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            {!battery?.present ? (
              <Plug size={22} color="#34d399" />
            ) : battery.charging ? (
              <BatteryCharging size={22} color="#34d399" />
            ) : (
              <Battery size={22} color={color} />
            )}
            <span style={{ fontSize: 28, fontWeight: 700, fontVariantNumeric: "tabular-nums" }}>
              {battery?.present ? `${pct} %` : "AC"}
            </span>
          </div>
          <span style={{ fontSize: 11, color: "var(--text-secondary)" }}>
            {remainingText}
          </span>
        </div>

        <div className="stat-bar-track" style={{ height: 7 }}>
          <div
            className="stat-bar-fill"
            style={{ width: `${pct}%`, background: color }}
          />
        </div>
      </div>
    </PanelShell>
  );
};
