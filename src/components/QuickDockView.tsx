import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  FolderOpen,
  Lock,
  Monitor,
  Settings,
  SlidersHorizontal,
  Terminal,
  Trash2,
  Trash,
} from "lucide-react";
import { PanelConfig } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

const ACTIONS = [
  { id: "explorer", label: "Průzkumník", icon: <FolderOpen /> },
  { id: "terminal", label: "Terminál", icon: <Terminal /> },
  {
    id: "desktop_peek",
    label: "Plocha",
    title: "Odsunout panely a zobrazit normální ikony plochy",
    icon: <Monitor />,
  },
  { id: "recycle_bin", label: "Koš", icon: <Trash /> },
  { id: "empty_recycle", label: "Vysypat koš", icon: <Trash2 /> },
  { id: "settings_win", label: "Windows", icon: <Settings /> },
  { id: "lock_pc", label: "Zamknout", icon: <Lock /> },
  { id: "app_settings", label: "Nastavení", icon: <SlidersHorizontal /> },
];

function chooseGridLayout(width: number, height: number): { cols: number; rows: number } {
  if (width <= 0 || height <= 0) return { cols: 4, rows: 2 };
  const ratio = width / height;
  if (ratio >= 4.2) return { cols: 8, rows: 1 };
  if (ratio >= 1.15) return { cols: 4, rows: 2 };
  if (ratio >= 0.42) return { cols: 2, rows: 4 };
  return { cols: 1, rows: 8 };
}

export const QuickDockView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const bodyRef = useRef<HTMLDivElement | null>(null);
  const [grid, setGrid] = useState<{ cols: number; rows: number }>({
    cols: 4,
    rows: 2,
  });

  useEffect(() => {
    const el = bodyRef.current;
    if (!el) return;
    const update = () => {
      const next = chooseGridLayout(el.clientWidth, el.clientHeight);
      setGrid((prev) =>
        prev.cols === next.cols && prev.rows === next.rows ? prev : next
      );
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const handleRun = (id: string) => {
    if (id === "app_settings") {
      invoke("open_settings_cmd").catch(() => {});
    } else if (id === "desktop_peek") {
      invoke("enter_desktop_peek_cmd").catch(() => {});
    } else {
      invoke("run_quick_action_cmd", { action: id }).catch(() => {});
    }
  };

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
    >
      <div ref={bodyRef} className="panel-body quick-dock-body">
        <div
          className="quick-dock-grid"
          style={{
            gridTemplateColumns: `repeat(${grid.cols}, minmax(0, 1fr))`,
            gridTemplateRows: `repeat(${grid.rows}, minmax(0, 1fr))`,
          }}
        >
          {ACTIONS.map((a) => (
            <button
              key={a.id}
              className="dock-tile"
              onClick={() => handleRun(a.id)}
              title={a.title ?? a.label}
            >
              <span className="dock-tile-icon">{a.icon}</span>
              <span className="dock-tile-label">{a.label}</span>
            </button>
          ))}
        </div>
      </div>
    </PanelShell>
  );
};
