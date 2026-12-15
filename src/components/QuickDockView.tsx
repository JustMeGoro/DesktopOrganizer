import React from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Camera,
  FolderOpen,
  Lock,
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
  { id: "explorer", label: "Průzkumník", icon: <FolderOpen size={17} /> },
  { id: "terminal", label: "Terminál", icon: <Terminal size={17} /> },
  { id: "screenshot", label: "Snímek", icon: <Camera size={17} /> },
  { id: "recycle_bin", label: "Koš", icon: <Trash size={17} /> },
  { id: "empty_recycle", label: "Vysypat koš", icon: <Trash2 size={17} /> },
  { id: "settings_win", label: "Windows", icon: <Settings size={17} /> },
  { id: "lock_pc", label: "Zamknout", icon: <Lock size={17} /> },
  { id: "app_settings", label: "Nastavení", icon: <SlidersHorizontal size={17} /> },
];

export const QuickDockView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const handleRun = (id: string) => {
    if (id === "app_settings") {
      invoke("open_settings_cmd").catch(() => {});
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
      <div className="panel-body">
        <div className="quick-dock-grid">
          {ACTIONS.map((a) => (
            <button
              key={a.id}
              className="dock-tile"
              onClick={() => handleRun(a.id)}
              title={a.label}
            >
              {a.icon}
              <span>{a.label}</span>
            </button>
          ))}
        </div>
      </div>
    </PanelShell>
  );
};
