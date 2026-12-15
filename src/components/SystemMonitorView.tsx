import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { BatteryCharging, Cpu, HardDrive, MemoryStick } from "lucide-react";
import { AppSettingsPayload, PanelConfig, SystemStats } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

function barColor(pct: number): string {
  if (pct >= 85) return "#f87171";
  if (pct >= 65) return "#fbbf24";
  return "#38bdf8";
}

export const SystemMonitorView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [stats, setStats] = useState<SystemStats | null>(null);
  const [showBattery, setShowBattery] = useState(true);

  useEffect(() => {
    invoke<AppSettingsPayload>("get_app_settings")
      .then((res) => setShowBattery(res.settings.showBatteryInMonitor ?? true))
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    listen<AppSettingsPayload>("settings-updated", (e) => {
      if (e.payload?.settings) {
        setShowBattery(e.payload.settings.showBatteryInMonitor ?? true);
      }
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    const fetchStats = () => {
      invoke<SystemStats>("get_system_stats").then(setStats).catch(() => {});
    };
    fetchStats();
    const id = setInterval(fetchStats, 4000);

    return () => {
      clearInterval(id);
      if (unlisten) unlisten();
    };
  }, []);

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
    >
      <div className="panel-body">
        {!stats ? (
          <div className="empty-dropzone">Načítám stav počítače...</div>
        ) : (
          <div className="stat-stack">
            <div className="stat-item">
              <div className="stat-row">
                <span className="stat-label">
                  <Cpu size={13} /> Procesor (CPU)
                </span>
                <span className="stat-val">{Math.round(stats.cpuPercent)} %</span>
              </div>
              <div className="stat-bar-track">
                <div
                  className="stat-bar-fill"
                  style={{
                    width: `${Math.min(100, stats.cpuPercent)}%`,
                    background: barColor(stats.cpuPercent),
                  }}
                />
              </div>
            </div>

            <div className="stat-item">
              <div className="stat-row">
                <span className="stat-label">
                  <MemoryStick size={13} /> Paměť (RAM)
                </span>
                <span className="stat-val">
                  {stats.ramUsedGb} / {stats.ramTotalGb} GB ({Math.round(stats.ramPercent)} %)
                </span>
              </div>
              <div className="stat-bar-track">
                <div
                  className="stat-bar-fill"
                  style={{
                    width: `${Math.min(100, stats.ramPercent)}%`,
                    background: barColor(stats.ramPercent),
                  }}
                />
              </div>
            </div>

            {stats.disks.slice(0, 3).map((d) => (
              <div key={d.mount} className="stat-item">
                <div className="stat-row">
                  <span className="stat-label">
                    <HardDrive size={13} /> Disk {d.mount}
                  </span>
                  <span className="stat-val">
                    {d.usedGb} / {d.totalGb} GB ({Math.round(d.percent)} %)
                  </span>
                </div>
                <div className="stat-bar-track">
                  <div
                    className="stat-bar-fill"
                    style={{
                      width: `${Math.min(100, d.percent)}%`,
                      background: barColor(d.percent),
                    }}
                  />
                </div>
              </div>
            ))}

            {showBattery && stats.battery.present && (
              <div className="stat-item">
                <div className="stat-row">
                  <span className="stat-label">
                    <BatteryCharging size={13} /> Baterie
                    {stats.battery.charging ? " (nabíjí se)" : ""}
                  </span>
                  <span className="stat-val">{stats.battery.percent} %</span>
                </div>
                <div className="stat-bar-track">
                  <div
                    className="stat-bar-fill"
                    style={{
                      width: `${stats.battery.percent}%`,
                      background:
                        stats.battery.percent <= 20
                          ? "#f87171"
                          : stats.battery.charging
                          ? "#34d399"
                          : "#60a5fa",
                    }}
                  />
                </div>
              </div>
            )}
          </div>
        )}
      </div>
    </PanelShell>
  );
};
