import React, { Suspense, lazy, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AppearanceSettings,
  AppSettingsPayload,
  DEFAULT_APPEARANCE,
  PanelConfig,
} from "./types";
import { applyAppearanceToDocument } from "./theme";

// Lazy-load each widget/window view so every WebView2 window only parses and keeps in JS heap
// the exact module it renders (significant per-window RAM & startup savings in production).
const IconContainerView = lazy(() =>
  import("./components/IconContainerView").then((m) => ({ default: m.IconContainerView }))
);
const FolderPortalView = lazy(() =>
  import("./components/FolderPortalView").then((m) => ({ default: m.FolderPortalView }))
);
const ClockWeatherView = lazy(() =>
  import("./components/ClockWeatherView").then((m) => ({ default: m.ClockWeatherView }))
);
const CalendarTasksView = lazy(() =>
  import("./components/CalendarTasksView").then((m) => ({ default: m.CalendarTasksView }))
);
const SystemMonitorView = lazy(() =>
  import("./components/SystemMonitorView").then((m) => ({ default: m.SystemMonitorView }))
);
const BatteryView = lazy(() =>
  import("./components/BatteryView").then((m) => ({ default: m.BatteryView }))
);
const RecentItemsView = lazy(() =>
  import("./components/RecentItemsView").then((m) => ({ default: m.RecentItemsView }))
);
const MediaControlView = lazy(() =>
  import("./components/MediaControlView").then((m) => ({ default: m.MediaControlView }))
);
const QuickDockView = lazy(() =>
  import("./components/QuickDockView").then((m) => ({ default: m.QuickDockView }))
);
const StickyNotesView = lazy(() =>
  import("./components/StickyNotesView").then((m) => ({ default: m.StickyNotesView }))
);
const ClipboardHistoryView = lazy(() =>
  import("./components/ClipboardHistoryView").then((m) => ({ default: m.ClipboardHistoryView }))
);
const PomodoroTimerView = lazy(() =>
  import("./components/PomodoroTimerView").then((m) => ({ default: m.PomodoroTimerView }))
);
const SchoolScheduleView = lazy(() =>
  import("./components/SchoolScheduleView").then((m) => ({ default: m.SchoolScheduleView }))
);
const FavoritesDockView = lazy(() =>
  import("./components/FavoritesDockView").then((m) => ({ default: m.FavoritesDockView }))
);
const SettingsView = lazy(() =>
  import("./components/SettingsView").then((m) => ({ default: m.SettingsView }))
);
const GridOverlayView = lazy(() =>
  import("./components/GridOverlayView").then((m) => ({ default: m.GridOverlayView }))
);
const PeekReturnView = lazy(() =>
  import("./components/PeekReturnView").then((m) => ({ default: m.PeekReturnView }))
);

export const App: React.FC = () => {
  const params = new URLSearchParams(window.location.search);
  const view = params.get("view");
  const panelId = params.get("panel") || "programs";

  const [panel, setPanel] = useState<PanelConfig | null>(null);

  useEffect(() => {
    if (view === "settings" || view === "grid-overlay" || view === "peek-return") return;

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

    let unlistenPaused: (() => void) | undefined;
    listen<boolean>("panels-paused", (event) => {
      document.documentElement.classList.toggle(
        "panels-paused",
        Boolean(event.payload)
      );
    })
      .then((fn) => {
        unlistenPaused = fn;
      })
      .catch(() => {});

    return () => {
      delete winAny.__applyDesktopSettings;
      window.removeEventListener("storage", handleStorage);
      if (unlistenSettings) unlistenSettings();
      if (unlistenPreview) unlistenPreview();
      if (unlistenPaused) unlistenPaused();
    };
  }, [view]);

  const loadPanel = async () => {
    if (view === "settings" || view === "grid-overlay" || view === "peek-return") return;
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
    if (view === "settings" || view === "grid-overlay" || view === "peek-return") return;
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
    return (
      <Suspense fallback={null}>
        <SettingsView />
      </Suspense>
    );
  }

  if (view === "grid-overlay") {
    return (
      <Suspense fallback={null}>
        <GridOverlayView />
      </Suspense>
    );
  }

  if (view === "peek-return") {
    return (
      <Suspense fallback={null}>
        <PeekReturnView />
      </Suspense>
    );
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

  const renderPanel = () => {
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

  return <Suspense fallback={null}>{renderPanel()}</Suspense>;
};

export default App;
