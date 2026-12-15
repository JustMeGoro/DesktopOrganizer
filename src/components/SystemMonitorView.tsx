import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Battery,
  BatteryCharging,
  Cpu,
  EyeOff,
  HardDrive,
  MemoryStick,
} from "lucide-react";
import { AppSettingsPayload, PanelConfig, SystemStats } from "../types";
import { usePanelActive } from "../hooks/usePanelActive";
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
  const isActive = usePanelActive();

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

    const handleApplied = (e: Event) => {
      const detail = (e as CustomEvent).detail;
      if (detail && typeof detail.showBatteryInMonitor === "boolean") {
        setShowBattery(detail.showBatteryInMonitor);
      }
    };
    window.addEventListener("desktop-settings-applied", handleApplied);

    return () => {
      if (unlisten) unlisten();
      window.removeEventListener("desktop-settings-applied", handleApplied);
    };
  }, []);

  useEffect(() => {
    if (!isActive) return;
    const fetchStats = () => {
      invoke<SystemStats>("get_system_stats").then(setStats).catch(() => {});
    };
    fetchStats();
    const id = setInterval(fetchStats, 5000);
    return () => clearInterval(id);
  }, [isActive]);

  const handleToggleBattery = async () => {
    const nextVal = !showBattery;
    setShowBattery(nextVal);
    try {
      const current = await invoke<AppSettingsPayload>("get_app_settings");
      const nextPayload: AppSettingsPayload = {
        ...current,
        settings: {
          ...current.settings,
          showBatteryInMonitor: nextVal,
        },
      };
      await invoke("update_app_settings", { payload: nextPayload });
      try {
        localStorage.setItem(
          "desktop-organizer-settings",
          JSON.stringify(nextPayload.settings)
        );
      } catch {
        // ignore storage errors
      }
    } catch {
      // ignore outside tauri
    }
  };

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
      headerActions={
        <button
          className={`icon-btn ${showBattery ? "" : "toggle-off"}`}
          onClick={handleToggleBattery}
          title={
            showBattery
              ? "Skrýt baterii v tomto widgetu"
              : "Zobrazit baterii v tomto widgetu"
          }
        >
          {showBattery ? <BatteryCharging size={13} /> : <Battery size={13} />}
        </button>
      }
      extraContextMenu={(closeMenu) => (
        <button
          className="context-menu-item"
          onClick={() => {
            closeMenu();
            handleToggleBattery();
          }}
        >
          {showBattery ? (
            <>
              <EyeOff size={13} />
              Skrýt baterii v tomto widgetu
            </>
          ) : (
            <>
              <BatteryCharging size={13} color="#34d399" />
              Zobrazit baterii v tomto widgetu
            </>
          )}
        </button>
      )}
    >
      <div className="panel-body sysmon-body">
        {!stats ? (
          <div className="empty-dropzone" style={{ height: "100%" }}>
            Načítám stav počítače...
          </div>
        ) : (
          <div className="stat-stack">
            <div className="stat-card">
              <div className="stat-row">
                <span className="stat-label">
                  <Cpu /> <span>Procesor (CPU)</span>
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

            <div className="stat-card">
              <div className="stat-row">
                <span className="stat-label">
                  <MemoryStick /> <span>Paměť (RAM)</span>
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
              <div key={d.mount} className="stat-card">
                <div className="stat-row">
                  <span className="stat-label">
                    <HardDrive /> <span>Disk {d.mount}</span>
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
              <div className="stat-card">
                <div className="stat-row">
                  <span className="stat-label">
                    <BatteryCharging />
                    <span>
                      Baterie{stats.battery.charging ? " (nabíjí se)" : ""}
                    </span>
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
