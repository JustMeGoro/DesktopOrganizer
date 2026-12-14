import React, { useState } from "react";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { ChevronDown, ChevronUp, Trash2 } from "lucide-react";
import { PanelConfig } from "../types";

interface PanelShellProps {
  panel: PanelConfig;
  isDragOver?: boolean;
  headerActions?: React.ReactNode;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
  children: React.ReactNode;
}

export const PanelShell: React.FC<PanelShellProps> = ({
  panel,
  isDragOver = false,
  headerActions,
  onUpdatePanel,
  onDeletePanel,
  children,
}) => {
  const [editingTitle, setEditingTitle] = useState(false);
  const [titleDraft, setTitleDraft] = useState(panel.title);

  const handleHeaderMouseDown = (e: React.MouseEvent) => {
    const target = e.target as HTMLElement;
    if (target.closest("button") || target.closest("input")) {
      return;
    }
    if (e.button === 0) {
      getCurrentWindow().startDragging().catch(() => {});
    }
  };

  const handleToggleCollapse = async () => {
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
    const cleaned = titleDraft.trim();
    if (cleaned && cleaned !== panel.title) {
      await onUpdatePanel({ ...panel, title: cleaned });
    } else {
      setTitleDraft(panel.title);
    }
  };

  return (
    <div
      className={`glass-panel ${isDragOver ? "drag-over" : ""}`}
      style={{ ["--panel-alpha" as string]: panel.opacity }}
    >
      <div
        className={`panel-header ${panel.collapsed ? "collapsed" : ""}`}
        onMouseDown={handleHeaderMouseDown}
      >
        <div
          className="panel-title-wrap"
          onDoubleClick={() => {
            setTitleDraft(panel.title);
            setEditingTitle(true);
          }}
        >
          <span
            className="panel-accent-dot"
            style={{
              backgroundColor: panel.accentColor || "#38bdf8",
              color: panel.accentColor || "#38bdf8",
            }}
          />
          {editingTitle ? (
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
            <span className="panel-title" title="Dvojklikem přejmenuješ">
              {panel.title}
            </span>
          )}
        </div>

        <div className="panel-actions">
          {headerActions}
          <button
            className="icon-btn"
            onClick={handleToggleCollapse}
            title={panel.collapsed ? "Rozbalit" : "Sbalit na lištu"}
          >
            {panel.collapsed ? <ChevronDown size={14} /> : <ChevronUp size={14} />}
          </button>
          <button
            className="icon-btn danger"
            onClick={onDeletePanel}
            title="Zavřít kontejner"
          >
            <Trash2 size={13} />
          </button>
        </div>
      </div>

      {!panel.collapsed && children}
    </div>
  );
};
