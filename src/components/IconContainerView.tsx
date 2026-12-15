import React, { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Box,
  ExternalLink,
  File,
  Folder,
  FolderOpen,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { FileEntry, PanelConfig } from "../types";
import { useCanvas } from "../context/CanvasContext";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

export const IconContainerView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const { setInteractiveOverlay } = useCanvas();
  const [files, setFiles] = useState<FileEntry[]>([]);
  const [isDragOver, setIsDragOver] = useState(false);
  const [showSearch, setShowSearch] = useState(false);
  const [query, setQuery] = useState("");
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    file: FileEntry;
  } | null>(null);

  useEffect(() => {
    if (!contextMenu) return;
    setInteractiveOverlay(true);
    return () => setInteractiveOverlay(false);
  }, [Boolean(contextMenu), setInteractiveOverlay]);

  const loadFiles = async () => {
    try {
      const result = await invoke<FileEntry[]>("get_panel_files", {
        panelId: panel.id,
      });
      setFiles(result);
    } catch {
      // ignore outside tauri
    }
  };

  useEffect(() => {
    loadFiles();
  }, [panel.id, panel.items]);

  useEffect(() => {
    const onDragOver = (e: Event) => {
      const detail = (e as CustomEvent<{ panelId: string | null }>).detail;
      setIsDragOver(detail?.panelId === panel.id);
    };
    const onFileDrop = async (e: Event) => {
      const detail = (e as CustomEvent<{ panelId: string; paths: string[] }>).detail;
      if (detail?.panelId !== panel.id) return;
      setIsDragOver(false);
      if (detail.paths.length > 0) {
        try {
          const updated = await invoke<FileEntry[]>("add_paths_to_panel", {
            panelId: panel.id,
            paths: detail.paths,
          });
          setFiles(updated);
        } catch {
          // ignore outside tauri
        }
      }
    };
    window.addEventListener("canvas-drag-over", onDragOver);
    window.addEventListener("canvas-file-drop", onFileDrop);
    return () => {
      window.removeEventListener("canvas-drag-over", onDragOver);
      window.removeEventListener("canvas-file-drop", onFileDrop);
    };
  }, [panel.id]);

  useEffect(() => {
    const closeMenu = () => setContextMenu(null);
    window.addEventListener("click", closeMenu);
    return () => window.removeEventListener("click", closeMenu);
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return files;
    return files.filter((f) => f.displayName.toLowerCase().includes(q));
  }, [files, query]);

  const handleAddFiles = async () => {
    const selected = await open({
      multiple: true,
      title: "Přidat soubory do kontejneru",
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    const updated = await invoke<FileEntry[]>("add_paths_to_panel", {
      panelId: panel.id,
      paths,
    });
    setFiles(updated);
  };

  const handleOpen = async (path: string) => {
    await invoke("open_file_path", { path });
  };

  const handleReveal = async (path: string) => {
    await invoke("reveal_file_path", { path });
  };

  const handleRemove = async (path: string) => {
    const updated = await invoke<FileEntry[]>("remove_path_from_panel", {
      panelId: panel.id,
      path,
    });
    setFiles(updated);
  };

  return (
    <PanelShell
      panel={panel}
      isDragOver={isDragOver}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
      headerActions={
        <>
          <button
            className="icon-btn"
            onClick={() => {
              setShowSearch((s) => !s);
              if (showSearch) setQuery("");
            }}
            title="Hledat v kontejneru"
          >
            <Search size={13} />
          </button>
          <button
            className="icon-btn"
            onClick={handleAddFiles}
            title="Přidat soubory"
          >
            <Plus size={14} />
          </button>
        </>
      }
    >
      {showSearch && (
        <div className="search-bar">
          <Search size={12} color="rgba(255,255,255,0.45)" />
          <input
            className="search-input"
            placeholder="Filtrovat položky..."
            value={query}
            autoFocus
            onChange={(e) => setQuery(e.target.value)}
          />
          {query && (
            <button className="icon-btn" onClick={() => setQuery("")}>
              <X size={12} />
            </button>
          )}
        </div>
      )}

      <div className="panel-body">
        {isDragOver && (
          <div className="drop-overlay">Pusť soubory nebo složky sem</div>
        )}

        {filtered.length === 0 ? (
          <div className="empty-dropzone">
            <div className="empty-dropzone-icon">
              <Box size={18} />
            </div>
            <div>
              {query
                ? "Nic neodpovídá hledání."
                : "Přetáhni sem soubory nebo složky z plochy."}
            </div>
          </div>
        ) : (
          <div className="icon-grid">
            {filtered.map((item) => (
              <div
                key={item.path}
                className="desktop-icon-card"
                title={item.path}
                onDoubleClick={() => handleOpen(item.path)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  setContextMenu({
                    x: Math.min(e.clientX, window.innerWidth - 180),
                    y: Math.min(e.clientY, window.innerHeight - 120),
                    file: item,
                  });
                }}
              >
                {item.iconDataUrl ? (
                  <img
                    className="desktop-icon-img"
                    src={item.iconDataUrl}
                    alt={item.displayName}
                    draggable={false}
                  />
                ) : (
                  <div className="desktop-icon-fallback">
                    {item.isDir ? <Folder size={20} /> : <File size={20} />}
                  </div>
                )}
                <span className="desktop-icon-label">{item.displayName}</span>
              </div>
            ))}
          </div>
        )}
      </div>

      {contextMenu && (
        <div
          className="context-menu"
          style={{ left: contextMenu.x, top: contextMenu.y }}
          onClick={(e) => e.stopPropagation()}
        >
          <button
            className="context-menu-item"
            onClick={() => {
              handleOpen(contextMenu.file.path);
              setContextMenu(null);
            }}
          >
            <ExternalLink size={13} /> Otevřít
          </button>
          <button
            className="context-menu-item"
            onClick={() => {
              handleReveal(contextMenu.file.path);
              setContextMenu(null);
            }}
          >
            <FolderOpen size={13} /> Zobrazit v Průzkumníku
          </button>
          <button
            className="context-menu-item danger"
            onClick={() => {
              handleRemove(contextMenu.file.path);
              setContextMenu(null);
            }}
          >
            <Trash2 size={13} /> Odebrat z kontejneru
          </button>
        </div>
      )}
    </PanelShell>
  );
};
