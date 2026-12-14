import React, { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  File,
  Folder,
  FolderOpen,
  LayoutGrid,
  List,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { FileEntry, PanelConfig } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

type SortKey = "name" | "modified" | "type" | "size";

function formatBytes(bytes: number): string {
  if (bytes <= 0) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  if (bytes < 1024 * 1024 * 1024)
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function formatDate(ts: number): string {
  if (!ts) return "—";
  const d = new Date(ts * 1000);
  return d.toLocaleDateString("cs-CZ", {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export const FolderPortalView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [files, setFiles] = useState<FileEntry[]>([]);
  const [showSearch, setShowSearch] = useState(false);
  const [query, setQuery] = useState("");
  const [sortKey, setSortKey] = useState<SortKey>("modified");
  const [sortAsc, setSortAsc] = useState(false);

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
  }, [panel.id, panel.folderPath]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<string>("folder-changed", (event) => {
      if (panel.folderPath && event.payload === panel.folderPath) {
        loadFiles();
      }
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, [panel.folderPath]);

  const handleSort = (key: SortKey) => {
    if (sortKey === key) {
      setSortAsc((a) => !a);
    } else {
      setSortKey(key);
      setSortAsc(key === "name");
    }
  };

  const sortedFiles = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = q
      ? files.filter((f) => f.displayName.toLowerCase().includes(q))
      : [...files];

    list.sort((a, b) => {
      let cmp = 0;
      if (sortKey === "name") {
        cmp = a.displayName.localeCompare(b.displayName, "cs");
      } else if (sortKey === "modified") {
        cmp = a.modifiedTs - b.modifiedTs;
      } else if (sortKey === "type") {
        cmp = a.fileType.localeCompare(b.fileType, "cs");
      } else if (sortKey === "size") {
        cmp = a.size - b.size;
      }
      return sortAsc ? cmp : -cmp;
    });
    return list;
  }, [files, query, sortKey, sortAsc]);

  const handlePickFolder = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Vyber složku pro živý portál",
    });
    if (typeof selected === "string") {
      const folderName = selected.split(/[\\/]/).filter(Boolean).pop();
      await onUpdatePanel({
        ...panel,
        folderPath: selected,
        title: folderName || panel.title,
      });
    }
  };

  const toggleViewMode = async () => {
    const nextMode = panel.viewMode === "list" ? "grid" : "list";
    await onUpdatePanel({ ...panel, viewMode: nextMode });
  };

  const openPath = (path: string) => {
    invoke("open_file_path", { path }).catch(() => {});
  };

  return (
    <PanelShell
      panel={panel}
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
            title="Hledat ve složce"
          >
            <Search size={13} />
          </button>
          <button
            className="icon-btn"
            onClick={toggleViewMode}
            title={panel.viewMode === "list" ? "Přepnout na mřížku" : "Přepnout na seznam"}
          >
            {panel.viewMode === "list" ? <LayoutGrid size={13} /> : <List size={13} />}
          </button>
          <button
            className="icon-btn"
            onClick={handlePickFolder}
            title="Změnit sledovanou složku"
          >
            <FolderOpen size={13} />
          </button>
          <button className="icon-btn" onClick={loadFiles} title="Obnovit">
            <RefreshCw size={12} />
          </button>
        </>
      }
    >
      {showSearch && (
        <div className="search-bar">
          <Search size={12} color="rgba(255,255,255,0.45)" />
          <input
            className="search-input"
            placeholder="Filtrovat soubory..."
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
        {sortedFiles.length === 0 ? (
          <div className="empty-dropzone">
            <Folder size={20} />
            <div>Složka je prázdná</div>
          </div>
        ) : panel.viewMode === "grid" ? (
          <div className="icon-grid">
            {sortedFiles.map((item) => (
              <div
                key={item.path}
                className="desktop-icon-card"
                title={item.path}
                onDoubleClick={() => openPath(item.path)}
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
        ) : (
          <table className="portal-table">
            <thead>
              <tr>
                <th onClick={() => handleSort("name")}>
                  Název {sortKey === "name" ? (sortAsc ? "↑" : "↓") : ""}
                </th>
                <th onClick={() => handleSort("modified")}>
                  Upraveno {sortKey === "modified" ? (sortAsc ? "↑" : "↓") : ""}
                </th>
                <th onClick={() => handleSort("type")}>
                  Typ {sortKey === "type" ? (sortAsc ? "↑" : "↓") : ""}
                </th>
                <th style={{ textAlign: "right" }} onClick={() => handleSort("size")}>
                  Velikost {sortKey === "size" ? (sortAsc ? "↑" : "↓") : ""}
                </th>
              </tr>
            </thead>
            <tbody>
              {sortedFiles.map((item) => (
                <tr
                  key={item.path}
                  className="portal-row"
                  title={item.path}
                  onDoubleClick={() => openPath(item.path)}
                >
                  <td>
                    <div className="portal-name-cell">
                      {item.iconDataUrl ? (
                        <img
                          className="portal-mini-icon"
                          src={item.iconDataUrl}
                          alt=""
                          draggable={false}
                        />
                      ) : item.isDir ? (
                        <Folder size={15} color="#fbbf24" />
                      ) : (
                        <File size={15} color="#93c5fd" />
                      )}
                      <span>{item.displayName}</span>
                    </div>
                  </td>
                  <td>{formatDate(item.modifiedTs)}</td>
                  <td>{item.fileType}</td>
                  <td>{formatBytes(item.size)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </PanelShell>
  );
};
