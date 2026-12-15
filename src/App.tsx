import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AppearanceSettings,
  AppSettingsPayload,
  DEFAULT_APPEARANCE,
  PanelConfig,
} from "./types";
import { applyAppearanceToDocument } from "./theme";
import { IconContainerView } from "./components/IconContainerView";
import { FolderPortalView } from "./components/FolderPortalView";
import { ClockWeatherView } from "./components/ClockWeatherView";
import { CalendarTasksView } from "./components/CalendarTasksView";
import { SystemMonitorView } from "./components/SystemMonitorView";
import { BatteryView } from "./components/BatteryView";
import { RecentItemsView } from "./components/RecentItemsView";
import { MediaControlView } from "./components/MediaControlView";
import { QuickDockView } from "./components/QuickDockView";
import { StickyNotesView } from "./components/StickyNotesView";
import { ClipboardHistoryView } from "./components/ClipboardHistoryView";
import { PomodoroTimerView } from "./components/PomodoroTimerView";
import { SchoolScheduleView } from "./components/SchoolScheduleView";
import { FavoritesDockView } from "./components/FavoritesDockView";
import { SettingsView } from "./components/SettingsView";
import { GridOverlayView } from "./components/GridOverlayView";

export const App: React.FC = () => {
  const params = new URLSearchParams(window.location.search);
  const view = params.get("view");
  const panelId = params.get("panel") || "programs";

  const [panel, setPanel] = useState<PanelConfig | null>(null);

  useEffect(() => {
    if (view === "settings" || view === "grid-overlay") return;

    const applyAndBroadcast = (raw: Partial<AppearanceSettings>) => {
      const merged = { ...DEFAULT_APPEARANCE, ...raw };
      applyAppearanceToDocument(merged);
      window.dispatchEvent(
        new CustomEvent("desktop-settings-applied", { detail: merged })
      );
    };

    const winAny = window as unknown as {
      __applyDesktopSettings?: (s: AppearanceSettings) => void;
    };
    winAny.__applyDesktopSettings = applyAndBroadcast;

    invoke<AppSettingsPayload>("get_app_settings")
      .then((res) => applyAndBroadcast(res.settings))
      .catch(() => applyAndBroadcast(DEFAULT_APPEARANCE));

    const handleStorage = (e: StorageEvent) => {
      if (e.key === "desktop-organizer-settings" && e.newValue) {
        try {
          applyAndBroadcast(JSON.parse(e.newValue));
        } catch {
          // ignore
        }
      }
    };
    window.addEventListener("storage", handleStorage);

    let unlistenSettings: (() => void) | undefined;
    listen<AppSettingsPayload>("settings-updated", (event) => {
      if (event.payload?.settings) {
        applyAndBroadcast(event.payload.settings);
      }
    })
      .then((fn) => {
        unlistenSettings = fn;
      })
      .catch(() => {});

    let unlistenPreview: (() => void) | undefined;
    listen<AppearanceSettings>("settings-preview", (event) => {
      if (event.payload) {
        applyAndBroadcast(event.payload);
      }
    })
      .then((fn) => {
        unlistenPreview = fn;
      })
      .catch(() => {});

    return () => {
      delete winAny.__applyDesktopSettings;
      window.removeEventListener("storage", handleStorage);
      if (unlistenSettings) unlistenSettings();
      if (unlistenPreview) unlistenPreview();
    };
  }, [view]);

  const loadPanel = async () => {
    if (view === "settings" || view === "grid-overlay") return;
    try {
      const cfg = await invoke<PanelConfig | null>("get_panel_config", {
        panelId,
      });
      if (cfg) {
        setPanel(cfg);
      }
    } catch {
      setPanel({
        id: panelId,
        kind: "icon-container",
        title: "Programy (Náhled)",
        x: 0,
        y: 0,
        width: 520,
        height: 260,
        collapsed: false,
        opacity: 0.35,
        accentColor: "#a1a1aa",
        items: [],
        viewMode: "grid",
      });
    }
  };

  useEffect(() => {
    if (view === "settings" || view === "grid-overlay") return;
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
  }, [panelId, view]);

  if (view === "settings") {
    return <SettingsView />;
  }

  if (view === "grid-overlay") {
    return <GridOverlayView />;
  }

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

  const common = {
    panel,
    onUpdatePanel: handleUpdatePanel,
    onDeletePanel: handleDeletePanel,
  };

  switch (panel.kind) {
    case "folder-portal":
      return <FolderPortalView {...common} />;
    case "clock-weather":
      return <ClockWeatherView {...common} />;
    case "calendar-tasks":
      return <CalendarTasksView {...common} />;
    case "system-monitor":
      return <SystemMonitorView {...common} />;
    case "battery":
      return <BatteryView {...common} />;
    case "recent-items":
      return <RecentItemsView {...common} />;
    case "media-control":
      return <MediaControlView {...common} />;
    case "quick-dock":
      return <QuickDockView {...common} />;
    case "sticky-notes":
      return <StickyNotesView {...common} />;
    case "clipboard-history":
      return <ClipboardHistoryView {...common} />;
    case "pomodoro-timer":
      return <PomodoroTimerView {...common} />;
    case "school-schedule":
      return <SchoolScheduleView {...common} />;
    case "favorites-dock":
      return <FavoritesDockView {...common} />;
    case "icon-container":
    default:
      return <IconContainerView {...common} />;
  }
};

export default App;
