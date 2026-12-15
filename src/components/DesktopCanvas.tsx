import React, {
  Suspense,
  lazy,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { LayoutGrid } from "lucide-react";
import {
  AppearanceSettings,
  AppSettingsPayload,
  CanvasStatePayload,
  DEFAULT_APPEARANCE,
  PanelConfig,
  WorkAreaRect,
} from "../types";
import { applyAppearanceToDocument } from "../theme";
import { CanvasContext } from "../context/CanvasContext";

const IconContainerView = lazy(() =>
  import("./IconContainerView").then((m) => ({ default: m.IconContainerView }))
);
const FolderPortalView = lazy(() =>
  import("./FolderPortalView").then((m) => ({ default: m.FolderPortalView }))
);
const ClockWeatherView = lazy(() =>
  import("./ClockWeatherView").then((m) => ({ default: m.ClockWeatherView }))
);
const CalendarTasksView = lazy(() =>
  import("./CalendarTasksView").then((m) => ({ default: m.CalendarTasksView }))
);
const SystemMonitorView = lazy(() =>
  import("./SystemMonitorView").then((m) => ({ default: m.SystemMonitorView }))
);
const BatteryView = lazy(() =>
  import("./BatteryView").then((m) => ({ default: m.BatteryView }))
);
const RecentItemsView = lazy(() =>
  import("./RecentItemsView").then((m) => ({ default: m.RecentItemsView }))
);
const MediaControlView = lazy(() =>
  import("./MediaControlView").then((m) => ({ default: m.MediaControlView }))
);
const QuickDockView = lazy(() =>
  import("./QuickDockView").then((m) => ({ default: m.QuickDockView }))
);
const StickyNotesView = lazy(() =>
  import("./StickyNotesView").then((m) => ({ default: m.StickyNotesView }))
);
const ClipboardHistoryView = lazy(() =>
  import("./ClipboardHistoryView").then((m) => ({ default: m.ClipboardHistoryView }))
);
const PomodoroTimerView = lazy(() =>
  import("./PomodoroTimerView").then((m) => ({ default: m.PomodoroTimerView }))
);
const SchoolScheduleView = lazy(() =>
  import("./SchoolScheduleView").then((m) => ({ default: m.SchoolScheduleView }))
);
const FavoritesDockView = lazy(() =>
  import("./FavoritesDockView").then((m) => ({ default: m.FavoritesDockView }))
);

type ResizeDir = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";

interface ActiveDragOp {
  panelId: string;
  mode: "move" | "resize";
  dir?: ResizeDir;
  startMouseX: number;
  startMouseY: number;
  origX: number;
  origY: number;
  origW: number;
  origH: number;
  collapsed: boolean;
  curX: number;
  curY: number;
  curW: number;
  curH: number;
}

interface GridPreviewCells {
  col: number;
  row: number;
  colSpan: number;
  rowSpan: number;
}

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

function computeSnapPreview(
  x: number,
  y: number,
  width: number,
  height: number,
  workArea: WorkAreaRect,
  settings: AppearanceSettings
): GridPreviewCells {
  const cols = clamp(settings.gridColumns || 6, 2, 16);
  const rows = clamp(settings.gridRows || 4, 2, 12);
  const gap = clamp(settings.gridGap ?? 14, 0, 40);
  const margin = clamp(settings.gridMargin ?? 16, 0, 60);

  const usableW = Math.max(200, workArea.width - 2 * margin);
  const usableH = Math.max(160, workArea.height - 2 * margin);
  const cellW = Math.max(40, (usableW - Math.max(0, cols - 1) * gap) / cols);
  const cellH = Math.max(40, (usableH - Math.max(0, rows - 1) * gap) / rows);
  const stepX = cellW + gap;
  const stepY = cellH + gap;

  const colSpan = clamp(Math.round((width + gap) / stepX), 1, cols);
  const rowSpan = clamp(Math.round((height + gap) / stepY), 1, rows);
  const col = clamp(Math.round((x - (workArea.x + margin)) / stepX), 0, cols - colSpan);
  const row = clamp(Math.round((y - (workArea.y + margin)) / stepY), 0, rows - rowSpan);

  return { col, row, colSpan, rowSpan };
}

function computePeekOffset(
  panel: PanelConfig,
  workArea: WorkAreaRect
): { dx: number; dy: number } {
  const h = panel.collapsed ? 42 : panel.height;
  const distLeft = Math.max(0, panel.x - workArea.x);
  const distRight = Math.max(0, workArea.x + workArea.width - (panel.x + panel.width));
  const distTop = Math.max(0, panel.y - workArea.y);
  const distBottom = Math.max(0, workArea.y + workArea.height - (panel.y + h));
  const minDist = Math.min(distLeft, distRight, distTop, distBottom);

  if (Math.abs(distLeft - minDist) < 0.5) {
    return { dx: -(distLeft + panel.width + 48), dy: 0 };
  }
  if (Math.abs(distRight - minDist) < 0.5) {
    return { dx: distRight + panel.width + 48, dy: 0 };
  }
  if (Math.abs(distTop - minDist) < 0.5) {
    return { dx: 0, dy: -(distTop + h + 48) };
  }
  return { dx: 0, dy: distBottom + h + 48 };
}

const RESIZE_DIRS: ResizeDir[] = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];

export const DesktopCanvas: React.FC = () => {
  const [panels, setPanels] = useState<PanelConfig[]>([]);
  const [settings, setSettings] = useState<AppearanceSettings>(DEFAULT_APPEARANCE);
  const [workArea, setWorkArea] = useState<WorkAreaRect>({
    x: 0,
    y: 0,
    width: window.innerWidth,
    height: window.innerHeight,
  });
  const [peekMode, setPeekMode] = useState(false);
  const [dragOp, setDragOp] = useState<ActiveDragOp | null>(null);
  const [ready, setReady] = useState(false);

  const panelsRef = useRef<PanelConfig[]>(panels);
  panelsRef.current = panels;
  const workAreaRef = useRef<WorkAreaRect>(workArea);
  workAreaRef.current = workArea;
  const settingsRef = useRef<AppearanceSettings>(settings);
  settingsRef.current = settings;
  const dragOpRef = useRef<ActiveDragOp | null>(dragOp);
  dragOpRef.current = dragOp;

  // Ref-counted interactive overlay tracker so context menus, modals, and active drags
  // guarantee WS_EX_TRANSPARENT is cleared across the entire canvas until closed.
  const overlayCountRef = useRef(0);
  const setInteractiveOverlay = useCallback((open: boolean) => {
    const prev = overlayCountRef.current;
    const next = Math.max(0, prev + (open ? 1 : -1));
    overlayCountRef.current = next;
    if ((prev === 0 && next > 0) || (prev > 0 && next === 0)) {
      invoke("set_canvas_interactive_cmd", { active: next > 0 }).catch(() => {});
    }
  }, []);

  const applyAndBroadcastSettings = useCallback((raw: Partial<AppearanceSettings>) => {
    const merged = { ...DEFAULT_APPEARANCE, ...raw };
    setSettings(merged);
    applyAppearanceToDocument(merged);
    window.dispatchEvent(
      new CustomEvent("desktop-settings-applied", { detail: merged })
    );
  }, []);

  useEffect(() => {
    const winAny = window as unknown as {
      __applyDesktopSettings?: (s: AppearanceSettings) => void;
    };
    winAny.__applyDesktopSettings = applyAndBroadcastSettings;

    invoke<CanvasStatePayload>("get_canvas_state")
      .then((res) => {
        setPanels(res.panels);
        setWorkArea(res.workArea);
        setPeekMode(Boolean(res.peekMode));
        applyAndBroadcastSettings(res.settings);
        setReady(true);
      })
      .catch(() => {
        applyAndBroadcastSettings(DEFAULT_APPEARANCE);
        setReady(true);
      });

    const handleStorage = (e: StorageEvent) => {
      if (e.key === "desktop-organizer-settings" && e.newValue) {
        try {
          applyAndBroadcastSettings(JSON.parse(e.newValue));
        } catch {
          // ignore
        }
      }
    };
    window.addEventListener("storage", handleStorage);

    const unlisteners: (() => void)[] = [];
    const sub = <T,>(eventName: string, handler: (payload: T) => void) => {
      listen<T>(eventName, (ev) => handler(ev.payload))
        .then((fn) => unlisteners.push(fn))
        .catch(() => {});
    };

    sub<PanelConfig[]>("canvas-panels-changed", (nextPanels) => {
      if (Array.isArray(nextPanels)) {
        setPanels(nextPanels);
      }
    });
    sub<WorkAreaRect>("canvas-work-area-changed", (nextWa) => {
      if (nextWa) setWorkArea(nextWa);
    });
    sub<boolean>("peek-mode-changed", (active) => {
      setPeekMode(Boolean(active));
    });
    sub<AppSettingsPayload>("settings-updated", (payload) => {
      if (payload?.settings) applyAndBroadcastSettings(payload.settings);
    });
    sub<AppearanceSettings>("settings-preview", (preview) => {
      if (preview) applyAndBroadcastSettings(preview);
    });
    sub<boolean>("panels-paused", (paused) => {
      document.documentElement.classList.toggle("panels-paused", Boolean(paused));
    });

    return () => {
      delete winAny.__applyDesktopSettings;
      window.removeEventListener("storage", handleStorage);
      for (const fn of unlisteners) fn();
    };
  }, [applyAndBroadcastSettings]);

  // Centralized external OS file drag-and-drop router (targets ONLY the exact container under cursor)
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let lastHoverPanelId: string | null = null;

    const hitTestDropPanel = (physX: number, physY: number): string | null => {
      const dpr = window.devicePixelRatio || 1;
      const wa = workAreaRef.current;
      const sx = wa.x + physX / dpr;
      const sy = wa.y + physY / dpr;
      for (const p of panelsRef.current) {
        if (p.kind !== "icon-container" && p.kind !== "favorites-dock") continue;
        const h = p.collapsed ? 42 : p.height;
        if (sx >= p.x && sx <= p.x + p.width && sy >= p.y && sy <= p.y + h) {
          return p.id;
        }
      }
      return null;
    };

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          const pos = event.payload.position;
          const hit = pos ? hitTestDropPanel(pos.x, pos.y) : lastHoverPanelId;
          if (hit !== lastHoverPanelId) {
            lastHoverPanelId = hit;
            window.dispatchEvent(
              new CustomEvent("canvas-drag-over", { detail: { panelId: hit } })
            );
          }
        } else if (event.payload.type === "leave") {
          if (lastHoverPanelId !== null) {
            lastHoverPanelId = null;
            window.dispatchEvent(
              new CustomEvent("canvas-drag-over", { detail: { panelId: null } })
            );
          }
        } else if (event.payload.type === "drop") {
          const pos = event.payload.position;
          const targetId =
            (pos ? hitTestDropPanel(pos.x, pos.y) : null) || lastHoverPanelId;
          lastHoverPanelId = null;
          window.dispatchEvent(
            new CustomEvent("canvas-drag-over", { detail: { panelId: null } })
          );
          if (targetId && event.payload.paths.length > 0) {
            window.dispatchEvent(
              new CustomEvent("canvas-file-drop", {
                detail: { panelId: targetId, paths: event.payload.paths },
              })
            );
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  // Global mouse move / up loop while dragging or resizing a panel (smooth 120 FPS CSS updates)
  useEffect(() => {
    if (!dragOp) return;

    const handleMouseMove = (e: MouseEvent) => {
      const cur = dragOpRef.current;
      if (!cur) return;
      const wa = workAreaRef.current;
      const dx = e.clientX - cur.startMouseX;
      const dy = e.clientY - cur.startMouseY;

      let nx = cur.origX;
      let ny = cur.origY;
      let nw = cur.origW;
      let nh = cur.origH;

      if (cur.mode === "move") {
        const effH = cur.collapsed ? 42 : cur.origH;
        nx = clamp(
          cur.origX + dx,
          wa.x + 4,
          Math.max(wa.x + 4, wa.x + wa.width - cur.origW - 4)
        );
        ny = clamp(
          cur.origY + dy,
          wa.y + 4,
          Math.max(wa.y + 4, wa.y + wa.height - effH - 4)
        );
      } else if (cur.dir) {
        const minW = 180;
        const minH = 100;
        const d = cur.dir;

        if (d.includes("e")) {
          nw = clamp(cur.origW + dx, minW, wa.x + wa.width - cur.origX - 4);
        }
        if (d.includes("s")) {
          nh = clamp(cur.origH + dy, minH, wa.y + wa.height - cur.origY - 4);
        }
        if (d.includes("w")) {
          const maxLeft = cur.origX + cur.origW - minW;
          nx = clamp(cur.origX + dx, wa.x + 4, maxLeft);
          nw = cur.origX + cur.origW - nx;
        }
        if (d.includes("n")) {
          const maxTop = cur.origY + cur.origH - minH;
          ny = clamp(cur.origY + dy, wa.y + 4, maxTop);
          nh = cur.origY + cur.origH - ny;
        }
      }

      const updated: ActiveDragOp = {
        ...cur,
        curX: Math.round(nx),
        curY: Math.round(ny),
        curW: Math.round(nw),
        curH: Math.round(nh),
      };
      dragOpRef.current = updated;
      setDragOp(updated);
    };

    const handleMouseUp = () => {
      const finished = dragOpRef.current;
      dragOpRef.current = null;
      setDragOp(null);
      setInteractiveOverlay(false);

      if (!finished) return;
      // Optimistically apply final dragged bounds, then commit to Rust for grid snap + collision shift
      setPanels((prev) =>
        prev.map((p) =>
          p.id === finished.panelId
            ? {
                ...p,
                x: finished.curX,
                y: finished.curY,
                width: finished.curW,
                height: finished.collapsed ? p.height : finished.curH,
              }
            : p
        )
      );

      invoke<PanelConfig[]>("commit_panel_bounds_cmd", {
        panelId: finished.panelId,
        x: finished.curX,
        y: finished.curY,
        width: finished.curW,
        height: finished.curH,
      })
        .then((snapped) => {
          if (Array.isArray(snapped)) setPanels(snapped);
        })
        .catch(() => {});
    };

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
    window.addEventListener("blur", handleMouseUp);
    return () => {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
      window.removeEventListener("blur", handleMouseUp);
    };
  }, [Boolean(dragOp), setInteractiveOverlay]);

  const startPanelDrag = useCallback(
    (panel: PanelConfig, e: React.MouseEvent) => {
      if (settingsRef.current.lockLayout) return;
      e.preventDefault();
      setInteractiveOverlay(true);
      const op: ActiveDragOp = {
        panelId: panel.id,
        mode: "move",
        startMouseX: e.clientX,
        startMouseY: e.clientY,
        origX: panel.x,
        origY: panel.y,
        origW: panel.width,
        origH: panel.height,
        collapsed: panel.collapsed,
        curX: panel.x,
        curY: panel.y,
        curW: panel.width,
        curH: panel.height,
      };
      dragOpRef.current = op;
      setDragOp(op);
    },
    [setInteractiveOverlay]
  );

  const startPanelResize = useCallback(
    (panel: PanelConfig, dir: ResizeDir, e: React.MouseEvent) => {
      if (settingsRef.current.lockLayout || panel.collapsed) return;
      e.preventDefault();
      e.stopPropagation();
      setInteractiveOverlay(true);
      const op: ActiveDragOp = {
        panelId: panel.id,
        mode: "resize",
        dir,
        startMouseX: e.clientX,
        startMouseY: e.clientY,
        origX: panel.x,
        origY: panel.y,
        origW: panel.width,
        origH: panel.height,
        collapsed: panel.collapsed,
        curX: panel.x,
        curY: panel.y,
        curW: panel.width,
        curH: panel.height,
      };
      dragOpRef.current = op;
      setDragOp(op);
    },
    [setInteractiveOverlay]
  );

  const handleUpdatePanel = useCallback(async (next: PanelConfig) => {
    setPanels((prev) => prev.map((p) => (p.id === next.id ? next : p)));
    try {
      await invoke("update_panel_config", { panel: next });
    } catch {
      // ignore outside tauri
    }
  }, []);

  const handleDeletePanel = useCallback(async (panelId: string) => {
    setPanels((prev) => prev.filter((p) => p.id !== panelId));
    try {
      await invoke("delete_panel", { panelId });
    } catch {
      // ignore outside tauri
    }
  }, []);

  const contextValue = useMemo(
    () => ({
      isSingleCanvas: true,
      startPanelDrag,
      setInteractiveOverlay,
    }),
    [startPanelDrag, setInteractiveOverlay]
  );

  const dragPreview = useMemo(() => {
    if (!dragOp || !settings.gridSnapEnabled || settings.lockLayout) return null;
    return computeSnapPreview(
      dragOp.curX,
      dragOp.curY,
      dragOp.curW,
      dragOp.collapsed ? 42 : dragOp.curH,
      workArea,
      settings
    );
  }, [dragOp, settings, workArea]);

  const showGridGuide =
    !peekMode &&
    (settings.showGridOverlay || Boolean(dragOp && settings.gridSnapEnabled && !settings.lockLayout));

  const renderWidget = (panel: PanelConfig) => {
    const common = {
      panel,
      onUpdatePanel: handleUpdatePanel,
      onDeletePanel: () => handleDeletePanel(panel.id),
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

  if (!ready) return null;

  const cols = clamp(settings.gridColumns || 6, 2, 16);
  const rows = clamp(settings.gridRows || 4, 2, 12);
  const gap = clamp(settings.gridGap ?? 14, 0, 40);
  const margin = clamp(settings.gridMargin ?? 16, 0, 60);

  return (
    <CanvasContext.Provider value={contextValue}>
      <div className="desktop-canvas">
        {/* Built-in Grid Guide & Drag Target Highlight (0 extra WebView2 windows!) */}
        {showGridGuide && (
          <>
            <div
              className={`desktop-grid-overlay ${dragPreview ? "dragging" : ""}`}
              style={{
                zIndex: 1,
                padding: `${margin}px`,
                gap: `${gap}px`,
                gridTemplateColumns: `repeat(${cols}, 1fr)`,
                gridTemplateRows: `repeat(${rows}, 1fr)`,
              }}
            >
              {Array.from({ length: cols * rows }, (_, i) => (
                <div key={i} className="desktop-grid-cell" />
              ))}
            </div>
            {dragPreview && (
              <div
                className="desktop-grid-preview-layer"
                style={{
                  zIndex: 2,
                  padding: `${margin}px`,
                  gap: `${gap}px`,
                  gridTemplateColumns: `repeat(${cols}, 1fr)`,
                  gridTemplateRows: `repeat(${rows}, 1fr)`,
                }}
              >
                <div
                  className="desktop-grid-target-slot"
                  style={{
                    gridColumn: `${dragPreview.col + 1} / span ${dragPreview.colSpan}`,
                    gridRow: `${dragPreview.row + 1} / span ${dragPreview.rowSpan}`,
                  }}
                >
                  <span className="desktop-grid-target-badge">
                    {dragPreview.colSpan}×{dragPreview.rowSpan}
                  </span>
                </div>
              </div>
            )}
          </>
        )}

        {/* All desktop widgets & containers inside ONE shared WebView2 renderer */}
        {panels.map((panel) => {
          const isBeingDragged = dragOp?.panelId === panel.id;
          const x = isBeingDragged ? dragOp.curX : panel.x;
          const y = isBeingDragged ? dragOp.curY : panel.y;
          const width = isBeingDragged ? dragOp.curW : panel.width;
          const height = panel.collapsed
            ? 42
            : isBeingDragged
            ? dragOp.curH
            : panel.height;

          const peekOffset = peekMode ? computePeekOffset(panel, workArea) : null;

          const slotStyle: React.CSSProperties = {
            left: `${x - workArea.x}px`,
            top: `${y - workArea.y}px`,
            width: `${width}px`,
            height: `${height}px`,
            zIndex: isBeingDragged ? 40 : 10,
            ...(peekOffset
              ? {
                  transform: `translate3d(${peekOffset.dx}px, ${peekOffset.dy}px, 0)`,
                }
              : undefined),
          };

          return (
            <div
              key={panel.id}
              className={`canvas-panel-slot ${isBeingDragged ? "is-dragging" : ""} ${
                peekMode ? "is-peeked" : ""
              }`}
              style={slotStyle}
            >
              <Suspense fallback={null}>{renderWidget(panel)}</Suspense>

              {!settings.lockLayout && !panel.collapsed && !peekMode && (
                <>
                  {RESIZE_DIRS.map((dir) => (
                    <div
                      key={dir}
                      className={`resize-handle resize-handle-${dir}`}
                      onMouseDown={(e) => startPanelResize(panel, dir, e)}
                    />
                  ))}
                </>
              )}
            </div>
          );
        })}

        {/* Built-in Desktop Peek return pill (0 extra WebView2 windows!) */}
        {peekMode && (
          <div className="canvas-peek-pill-wrap">
            <button
              className="peek-return-btn"
              onClick={() => invoke("exit_desktop_peek_cmd").catch(() => {})}
              title="Skrýt ikony plochy a plynule vrátit okna zpět"
            >
              <LayoutGrid size={15} />
              <span>Zpět na panely</span>
            </button>
          </div>
        )}
      </div>
    </CanvasContext.Provider>
  );
};
