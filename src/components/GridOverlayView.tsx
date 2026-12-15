import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AppearanceSettings, AppSettingsPayload, DEFAULT_APPEARANCE } from "../types";

interface GridDragPreview {
  active: boolean;
  col: number;
  row: number;
  colSpan: number;
  rowSpan: number;
}

export const GridOverlayView: React.FC = () => {
  const [settings, setSettings] = useState<AppearanceSettings>(DEFAULT_APPEARANCE);
  const [preview, setPreview] = useState<GridDragPreview | null>(null);

  useEffect(() => {
    invoke<AppSettingsPayload>("get_app_settings")
      .then((res) => setSettings({ ...DEFAULT_APPEARANCE, ...res.settings }))
      .catch(() => {});

    let unlistenSettings: (() => void) | undefined;
    listen<AppSettingsPayload>("settings-updated", (event) => {
      if (event.payload?.settings) {
        setSettings({ ...DEFAULT_APPEARANCE, ...event.payload.settings });
      }
    })
      .then((fn) => {
        unlistenSettings = fn;
      })
      .catch(() => {});

    let unlistenPreview: (() => void) | undefined;
    listen<GridDragPreview>("grid-drag-preview", (event) => {
      if (event.payload?.active) {
        setPreview(event.payload);
      } else {
        setPreview(null);
      }
    })
      .then((fn) => {
        unlistenPreview = fn;
      })
      .catch(() => {});

    return () => {
      if (unlistenSettings) unlistenSettings();
      if (unlistenPreview) unlistenPreview();
    };
  }, []);

  const cols = Math.max(3, Math.min(12, settings.gridColumns || 6));
  const rows = Math.max(2, Math.min(8, settings.gridRows || 4));
  const total = cols * rows;

  const gridStyle: React.CSSProperties = {
    padding: `${settings.gridMargin}px`,
    gap: `${settings.gridGap}px`,
    gridTemplateColumns: `repeat(${cols}, 1fr)`,
    gridTemplateRows: `repeat(${rows}, 1fr)`,
  };

  return (
    <div className="desktop-grid-root">
      {/* Subtle background cell outlines */}
      <div
        className={`desktop-grid-overlay ${preview ? "dragging" : ""}`}
        style={gridStyle}
      >
        {Array.from({ length: total }, (_, idx) => {
          const r = Math.floor(idx / cols) + 1;
          const c = (idx % cols) + 1;
          return (
            <div key={idx} className="desktop-grid-cell">
              <span className="desktop-grid-cell-coord">
                {c}×{r}
              </span>
            </div>
          );
        })}
      </div>

      {/* Live target ghost slot showing exact snapped position & size while dragging/resizing */}
      {preview && (
        <div className="desktop-grid-preview-layer" style={gridStyle}>
          <div
            className="desktop-grid-target-slot"
            style={{
              gridColumn: `${preview.col + 1} / span ${preview.colSpan}`,
              gridRow: `${preview.row + 1} / span ${preview.rowSpan}`,
            }}
          >
            <span className="desktop-grid-target-badge">
              {preview.colSpan} × {preview.rowSpan}
            </span>
          </div>
        </div>
      )}
    </div>
  );
};
