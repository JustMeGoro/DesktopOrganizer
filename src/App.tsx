import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { PanelConfig } from "./types";
import { IconContainerView } from "./components/IconContainerView";
import { FolderPortalView } from "./components/FolderPortalView";
import { ClockWeatherView } from "./components/ClockWeatherView";
import { CalendarTasksView } from "./components/CalendarTasksView";

export const App: React.FC = () => {
  const [panel, setPanel] = useState<PanelConfig | null>(null);

  const panelId = new URLSearchParams(window.location.search).get("panel") || "programs";

  const loadPanel = async () => {
    try {
      const cfg = await invoke<PanelConfig | null>("get_panel_config", {
        panelId,
      });
      if (cfg) {
        setPanel(cfg);
      }
    } catch {
      // Fallback preview when opened directly in browser without Tauri
      setPanel({
        id: panelId,
        kind: "icon-container",
        title: "Programy (Náhled)",
        x: 0,
        y: 0,
        width: 520,
        height: 260,
        collapsed: false,
        opacity: 0.56,
        accentColor: "#60a5fa",
        items: [],
        viewMode: "grid",
      });
    }
  };

  useEffect(() => {
    loadPanel();

    let unlisten: (() => void) | undefined;
    listen<string>("panel-updated", (event) => {
      if (event.payload === panelId || event.payload === "all") {
        loadPanel();
      }
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, [panelId]);

  const handleUpdatePanel = async (next: PanelConfig) => {
    setPanel(next);
    try {
      await invoke("update_panel_config", { panel: next });
    } catch {
      // ignore outside tauri
    }
  };

  const handleDeletePanel = async () => {
    try {
      await invoke("delete_panel", { panelId });
    } catch {
      // ignore outside tauri
    }
  };

  if (!panel) {
    return null;
  }

  switch (panel.kind) {
    case "folder-portal":
      return (
        <FolderPortalView
          panel={panel}
          onUpdatePanel={handleUpdatePanel}
          onDeletePanel={handleDeletePanel}
        />
      );
    case "clock-weather":
      return (
        <ClockWeatherView
          panel={panel}
          onUpdatePanel={handleUpdatePanel}
          onDeletePanel={handleDeletePanel}
        />
      );
    case "calendar-tasks":
      return (
        <CalendarTasksView
          panel={panel}
          onUpdatePanel={handleUpdatePanel}
          onDeletePanel={handleDeletePanel}
        />
      );
    case "icon-container":
    default:
      return (
        <IconContainerView
          panel={panel}
          onUpdatePanel={handleUpdatePanel}
          onDeletePanel={handleDeletePanel}
        />
      );
  }
};

export default App;
