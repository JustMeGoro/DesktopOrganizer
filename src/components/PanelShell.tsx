import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import {
  ChevronDown,
  ChevronUp,
  FolderPlus,
  LayoutDashboard,
  Lock,
  PlusSquare,
  SlidersHorizontal,
  Trash2,
} from "lucide-react";
import { AppSettingsPayload, PanelConfig } from "../types";

interface PanelShellProps {
  panel: PanelConfig;
  isDragOver?: boolean;
  headerBadge?: React.ReactNode;
  headerActions?: React.ReactNode;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
  children: React.ReactNode;
}

export const PanelShell: React.FC<PanelShellProps> = ({
  panel,
  isDragOver = false,
  headerBadge,
  headerActions,
  onUpdatePanel,
  onDeletePanel,
  children,
}) => {
  const [editingTitle, setEditingTitle] = useState(false);
  const [titleDraft, setTitleDraft] = useState(panel.title);
  const [isLocked, setIsLocked] = useState(
    () => document.documentElement.dataset.locked === "true"
  );
  const [panelMenu, setPanelMenu] = useState<{ x: number; y: number } | null>(
    null
  );

  useEffect(() => {
    invoke<AppSettingsPayload>("get_app_settings")
      .then((res) => setIsLocked(Boolean(res.settings.lockLayout)))
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    listen<AppSettingsPayload>("settings-updated", (event) => {
      if (event.payload?.settings) {
        setIsLocked(Boolean(event.payload.settings.lockLayout));
        if (event.payload.settings.lockLayout) {
          setEditingTitle(false);
        }
      }
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    const handleStorage = (e: StorageEvent) => {
      if (e.key === "desktop-organizer-settings" && e.newValue) {
        try {
          const parsed = JSON.parse(e.newValue);
          setIsLocked(Boolean(parsed.lockLayout));
          if (parsed.lockLayout) setEditingTitle(false);
        } catch {
          // ignore
        }
      }
    };
    window.addEventListener("storage", handleStorage);

    const handleApplied = (e: Event) => {
      const detail = (e as CustomEvent).detail;
      if (detail && typeof detail.lockLayout === "boolean") {
        setIsLocked(detail.lockLayout);
        if (detail.lockLayout) setEditingTitle(false);
      }
    };
    window.addEventListener("desktop-settings-applied", handleApplied);

    const close = () => setPanelMenu(null);
    window.addEventListener("click", close);
    return () => {
      if (unlisten) unlisten();
      window.removeEventListener("storage", handleStorage);
      window.removeEventListener("desktop-settings-applied", handleApplied);
      window.removeEventListener("click", close);
    };
  }, []);

  const handleHeaderMouseDown = (e: React.MouseEvent) => {
    if (isLocked || document.documentElement.dataset.locked === "true") {
      return;
    }
    const target = e.target as HTMLElement;
    if (target.closest("button") || target.closest("input")) {
      return;
    }
    if (e.button === 0) {
      getCurrentWindow().startDragging().catch(() => {});
    }
  };

  const handleAutoArrange = async () => {
    setPanelMenu(null);
    if (isLocked) return;
    try {
      await invoke("auto_arrange_windows");
    } catch {
      // ignore outside tauri
    }
  };

  const handleCreatePanel = async (kind: string) => {
    setPanelMenu(null);
    if (isLocked) return;
    try {
      await invoke("create_panel_cmd", { kind });
    } catch {
      // ignore outside tauri
    }
  };

  const handleToggleCollapse = async () => {
    setPanelMenu(null);
    if (isLocked) return;
    const nextCollapsed = !panel.collapsed;
    const win = getCurrentWindow();
    const targetHeight = nextCollapsed ? 42 : Math.max(panel.height, 140);
    try {
      await win.setSize(new LogicalSize(panel.width, targetHeight));
    } catch {
      // ignore in browser preview
    }
    await onUpdatePanel({ ...panel, collapsed: nextCollapsed });
  };

  const commitTitle = async () => {
    setEditingTitle(false);
    if (isLocked) return;
    const cleaned = titleDraft.trim();
    if (cleaned && cleaned !== panel.title) {
      await onUpdatePanel({ ...panel, title: cleaned });
    } else {
      setTitleDraft(panel.title);
    }
  };

  return (
    <div
      className={`glass-panel ${isDragOver ? "drag-over" : ""} ${
        isLocked ? "locked" : ""
      }`}
      style={{ ["--panel-alpha" as string]: panel.opacity }}
      onContextMenu={(e) => {
        e.preventDefault();
        setPanelMenu({
          x: Math.min(e.clientX, Math.max(8, window.innerWidth - 225)),
          y: Math.min(e.clientY, Math.max(8, window.innerHeight - 175)),
        });
      }}
    >
      <div
        className={`panel-header ${panel.collapsed ? "collapsed" : ""} ${
          isLocked ? "locked" : ""
        }`}
        onMouseDown={handleHeaderMouseDown}
      >
        <div
          className="panel-title-wrap"
          onDoubleClick={() => {
            if (isLocked) return;
            setTitleDraft(panel.title);
            setEditingTitle(true);
          }}
        >
          <span
            className="panel-accent-dot"
            style={{
              backgroundColor: "var(--accent)",
              color: "var(--accent)",
            }}
          />
          {editingTitle && !isLocked ? (
            <input
              className="panel-title-input"
              value={titleDraft}
              autoFocus
              onChange={(e) => setTitleDraft(e.target.value)}
              onBlur={commitTitle}
              onKeyDown={(e) => {
                if (e.key === "Enter") commitTitle();
                if (e.key === "Escape") {
                  setEditingTitle(false);
                  setTitleDraft(panel.title);
                }
              }}
            />
          ) : (
            <span
              className="panel-title"
              title={
                isLocked
                  ? "Rozložení je zamknuté (odemkni v Nastavení)"
                  : "Dvojklikem přejmenuješ"
              }
            >
              {panel.title}
            </span>
          )}
          {headerBadge}
        </div>

        <div className="panel-actions">
          {isLocked ? (
            <span
              className="panel-lock-indicator"
              title="Rozložení je zamknuté — odemkneš v Nastavení → Profily a plocha"
            >
              <Lock size={12} />
            </span>
          ) : (
            <>
              {headerActions}
              <button
                className="icon-btn"
                onClick={handleAutoArrange}
                title="Automaticky seřadit všechna okna na obrazovku"
              >
                <LayoutDashboard size={13} />
              </button>
              <button
                className="icon-btn"
                onClick={handleToggleCollapse}
                title={panel.collapsed ? "Rozbalit" : "Sbalit na lištu"}
              >
                {panel.collapsed ? (
                  <ChevronDown size={14} />
                ) : (
                  <ChevronUp size={14} />
                )}
              </button>
              <button
                className="icon-btn danger"
                onClick={onDeletePanel}
                title="Zavřít kontejner"
              >
                <Trash2 size={13} />
              </button>
            </>
          )}
        </div>
      </div>

      {!panel.collapsed && children}

      {panelMenu && (
        <div
          className="context-menu"
          style={{ left: panelMenu.x, top: panelMenu.y, minWidth: 215 }}
          onClick={(e) => e.stopPropagation()}
        >
          {isLocked ? (
            <button
              className="context-menu-item"
              onClick={() => {
                setPanelMenu(null);
                invoke("open_settings_cmd").catch(() => {});
              }}
            >
              <Lock size={13} color="#fbbf24" />
              Odemknout v Nastavení...
            </button>
          ) : (
            <>
              <button className="context-menu-item" onClick={handleAutoArrange}>
                <LayoutDashboard size={13} color="#38bdf8" />
                Automaticky seřadit okna
              </button>
              <button
                className="context-menu-item"
                onClick={() => handleCreatePanel("icon-container")}
              >
                <PlusSquare size={13} />
                Nový kontejner na ikony
              </button>
              <button
                className="context-menu-item"
                onClick={() => handleCreatePanel("folder-portal")}
              >
                <FolderPlus size={13} />
                Nová živá složka
              </button>
              <button
                className="context-menu-item"
                onClick={() => {
                  setPanelMenu(null);
                  invoke("open_settings_cmd").catch(() => {});
                }}
              >
                <SlidersHorizontal size={13} />
                Nastavení vzhledu...
              </button>
              <button
                className="context-menu-item"
                onClick={handleToggleCollapse}
              >
                {panel.collapsed ? (
                  <ChevronDown size={13} />
                ) : (
                  <ChevronUp size={13} />
                )}
                {panel.collapsed ? "Rozbalit" : "Sbalit na lištu"}
              </button>
              <button
                className="context-menu-item danger"
                onClick={() => {
                  setPanelMenu(null);
                  onDeletePanel();
                }}
              >
                <Trash2 size={13} />
                Zavřít kontejner
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
};
