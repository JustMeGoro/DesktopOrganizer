import React, { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeft,
  File,
  FolderPlus,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import {
  FavoritesDockData,
  FileEntry,
  PanelConfig,
  ResolvedFavoritesDock,
} from "../types";
import { useCanvas } from "../context/CanvasContext";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

export const FavoritesDockView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const { setInteractiveOverlay } = useCanvas();
  const [dock, setDock] = useState<ResolvedFavoritesDock>({
    pinnedApps: [],
    folders: [],
  });
  const [openFolderId, setOpenFolderId] = useState<string | null>(null);
  const [editingFolderName, setEditingFolderName] = useState(false);
  const [folderNameDraft, setFolderNameDraft] = useState("");
  const [pickerTarget, setPickerTarget] = useState<"root" | string | null>(null);
  const [installedApps, setInstalledApps] = useState<FileEntry[]>([]);
  const [loadingApps, setLoadingApps] = useState(false);
  const [appQuery, setAppQuery] = useState("");
  const [isDragOver, setIsDragOver] = useState(false);

  const hasModalOpen = Boolean(openFolderId || pickerTarget);
  useEffect(() => {
    if (!hasModalOpen) return;
    setInteractiveOverlay(true);
    return () => setInteractiveOverlay(false);
  }, [hasModalOpen, setInteractiveOverlay]);

  const loadDock = async () => {
    try {
      const res = await invoke<ResolvedFavoritesDock>("get_favorites_dock_resolved");
      setDock(res);
    } catch {
      // ignore outside tauri
    }
  };

  useEffect(() => {
    loadDock();
    let unlisten: (() => void) | undefined;
    listen("favorites-updated", loadDock)
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (pickerTarget) setPickerTarget(null);
        else if (openFolderId) setOpenFolderId(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pickerTarget, openFolderId]);

  const toRawData = (current: ResolvedFavoritesDock): FavoritesDockData => ({
    pinnedApps: current.pinnedApps.map((a) => a.path),
    folders: current.folders.map((f) => ({
      id: f.id,
      name: f.name,
      paths: f.apps.map((a) => a.path),
    })),
  });

  const persistRaw = async (data: FavoritesDockData) => {
    await invoke("save_favorites_dock", { data }).catch(() => {});
    await loadDock();
  };

  useEffect(() => {
    const onDragOver = (e: Event) => {
      const detail = (e as CustomEvent<{ panelId: string | null }>).detail;
      setIsDragOver(detail?.panelId === panel.id);
    };
    const onFileDrop = async (e: Event) => {
      const detail = (e as CustomEvent<{ panelId: string; paths: string[] }>).detail;
      if (detail?.panelId !== panel.id) return;
      setIsDragOver(false);
      const dropped = detail.paths;
      if (!dropped.length) return;
      const raw = toRawData(dock);
      if (openFolderId) {
        const folder = raw.folders.find((f) => f.id === openFolderId);
        if (folder) {
          for (const p of dropped) {
            if (!folder.paths.includes(p)) folder.paths.push(p);
          }
        }
      } else {
        for (const p of dropped) {
          if (!raw.pinnedApps.includes(p)) raw.pinnedApps.push(p);
        }
      }
      await persistRaw(raw);
    };
    window.addEventListener("canvas-drag-over", onDragOver);
    window.addEventListener("canvas-file-drop", onFileDrop);
    return () => {
      window.removeEventListener("canvas-drag-over", onDragOver);
      window.removeEventListener("canvas-file-drop", onFileDrop);
    };
  }, [panel.id, dock, openFolderId]);

  const openPicker = async (target: "root" | string) => {
    setPickerTarget(target);
    setAppQuery("");
    if (installedApps.length === 0) {
      setLoadingApps(true);
      try {
        const list = await invoke<FileEntry[]>("discover_installed_apps_cmd");
        setInstalledApps(list);
      } catch {
        // ignore
      } finally {
        setLoadingApps(false);
      }
    }
  };

  const addPathToTarget = async (path: string, target: "root" | string) => {
    const raw = toRawData(dock);
    if (target === "root") {
      if (!raw.pinnedApps.includes(path)) raw.pinnedApps.push(path);
    } else {
      const folder = raw.folders.find((f) => f.id === target);
      if (folder && !folder.paths.includes(path)) {
        folder.paths.push(path);
      }
    }
    await persistRaw(raw);
  };

  const browseAndAddFile = async (target: "root" | string) => {
    const selected = await open({
      multiple: true,
      title: "Vyber aplikaci nebo zástupce",
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    const raw = toRawData(dock);
    if (target === "root") {
      for (const p of paths) {
        if (!raw.pinnedApps.includes(p)) raw.pinnedApps.push(p);
      }
    } else {
      const folder = raw.folders.find((f) => f.id === target);
      if (folder) {
        for (const p of paths) {
          if (!folder.paths.includes(p)) folder.paths.push(p);
        }
      }
    }
    setPickerTarget(null);
    await persistRaw(raw);
  };

  const removeApp = async (path: string, folderId: string | null) => {
    const raw = toRawData(dock);
    if (folderId) {
      const folder = raw.folders.find((f) => f.id === folderId);
      if (folder) folder.paths = folder.paths.filter((p) => p !== path);
    } else {
      raw.pinnedApps = raw.pinnedApps.filter((p) => p !== path);
    }
    await persistRaw(raw);
  };

  const createFolder = async () => {
    const raw = toRawData(dock);
    const id = `folder-${Date.now().toString(36)}`;
    raw.folders.push({ id, name: "Nová složka", paths: [] });
    await persistRaw(raw);
    setOpenFolderId(id);
    setFolderNameDraft("Nová složka");
    setEditingFolderName(true);
  };

  const deleteFolder = async (id: string) => {
    const raw = toRawData(dock);
    raw.folders = raw.folders.filter((f) => f.id !== id);
    setOpenFolderId(null);
    await persistRaw(raw);
  };

  const commitFolderName = async () => {
    setEditingFolderName(false);
    if (!openFolderId) return;
    const trimmed = folderNameDraft.trim();
    if (!trimmed) return;
    const raw = toRawData(dock);
    const folder = raw.folders.find((f) => f.id === openFolderId);
    if (folder && folder.name !== trimmed) {
      folder.name = trimmed;
      await persistRaw(raw);
    }
  };

  const launchApp = (path: string) => {
    invoke("open_file_path", { path }).catch(() => {});
  };

  const activeFolder = useMemo(
    () => dock.folders.find((f) => f.id === openFolderId) || null,
    [dock.folders, openFolderId]
  );

  const filteredInstalled = useMemo(() => {
    const q = appQuery.trim().toLowerCase();
    if (!q) return installedApps.slice(0, 40);
    return installedApps
      .filter((a) => a.displayName.toLowerCase().includes(q))
      .slice(0, 40);
  }, [installedApps, appQuery]);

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
            onClick={createFolder}
            title="Nová malá složka aplikací (jako Office)"
          >
            <FolderPlus size={13} />
          </button>
          <button
            className="icon-btn"
            onClick={() => openPicker(openFolderId || "root")}
            title="Připnout aplikaci"
          >
            <Plus size={14} />
          </button>
        </>
      }
    >
      <div className="panel-body" style={{ position: "relative" }}>
        {isDragOver && (
          <div className="drop-overlay">
            {activeFolder
              ? `Přidat do složky „${activeFolder.name}“`
              : "Připnout do Oblíbených aplikací"}
          </div>
        )}

        {pickerTarget ? (
          <div className="app-picker-view">
            <div className="app-picker-top">
              <button
                className="icon-btn"
                onClick={() => setPickerTarget(null)}
                title="Zpět"
              >
                <ArrowLeft size={14} />
              </button>
              <div className="app-picker-search">
                <Search size={12} style={{ opacity: 0.6 }} />
                <input
                  className="search-input"
                  placeholder="Hledat (Word, Excel, Notion, Blender, Hrot...)"
                  value={appQuery}
                  autoFocus
                  onChange={(e) => setAppQuery(e.target.value)}
                />
              </div>
              <button
                className="schedule-mode-pill"
                onClick={() => browseAndAddFile(pickerTarget)}
              >
                Soubor...
              </button>
            </div>

            <div className="app-picker-list">
              {loadingApps ? (
                <div className="empty-dropzone" style={{ minHeight: 70 }}>
                  Hledám nainstalované aplikace...
                </div>
              ) : filteredInstalled.length === 0 ? (
                <div className="empty-dropzone" style={{ minHeight: 70 }}>
                  Nenalezeno — zkus tlačítko „Soubor...“ nebo přetáhni zástupce myší.
                </div>
              ) : (
                filteredInstalled.map((app) => (
                  <button
                    key={app.path}
                    className="app-picker-item"
                    onClick={() => {
                      addPathToTarget(app.path, pickerTarget);
                      setPickerTarget(null);
                    }}
                  >
                    {app.iconDataUrl ? (
                      <img
                        className="portal-mini-icon"
                        src={app.iconDataUrl}
                        alt=""
                        draggable={false}
                      />
                    ) : (
                      <File size={16} />
                    )}
                    <span>{app.displayName}</span>
                    <Plus size={12} style={{ marginLeft: "auto", opacity: 0.6 }} />
                  </button>
                ))
              )}
            </div>
          </div>
        ) : activeFolder ? (
          /* Smoothly expanded iOS-style App Folder */
          <div className="app-folder-expanded">
            <div className="app-folder-exp-header">
              <button
                className="icon-btn"
                onClick={() => {
                  setOpenFolderId(null);
                  setEditingFolderName(false);
                }}
                title="Zavřít složku (Esc)"
              >
                <ArrowLeft size={14} />
              </button>
              {editingFolderName ? (
                <input
                  className="panel-title-input"
                  value={folderNameDraft}
                  autoFocus
                  onChange={(e) => setFolderNameDraft(e.target.value)}
                  onBlur={commitFolderName}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") commitFolderName();
                    if (e.key === "Escape") setEditingFolderName(false);
                  }}
                />
              ) : (
                <span
                  className="app-folder-exp-title"
                  title="Dvojklikem přejmenuješ složku"
                  onDoubleClick={() => {
                    setFolderNameDraft(activeFolder.name);
                    setEditingFolderName(true);
                  }}
                >
                  {activeFolder.name}
                </span>
              )}
              <div style={{ marginLeft: "auto", display: "flex", gap: 3 }}>
                <button
                  className="icon-btn"
                  onClick={() => openPicker(activeFolder.id)}
                  title="Přidat aplikaci do složky"
                >
                  <Plus size={14} />
                </button>
                <button
                  className="icon-btn danger"
                  onClick={() => deleteFolder(activeFolder.id)}
                  title="Smazat tuto složku"
                >
                  <Trash2 size={13} />
                </button>
              </div>
            </div>

            {activeFolder.apps.length === 0 ? (
              <div className="empty-dropzone" style={{ minHeight: 72 }}>
                <div>Složka je prázdná — klikni na + nebo sem přetáhni aplikace</div>
              </div>
            ) : (
              <div className="fav-dock-grid">
                {activeFolder.apps.map((app) => (
                  <div
                    key={app.path}
                    className="fav-app-tile"
                    title={app.displayName}
                    onClick={() => launchApp(app.path)}
                  >
                    <button
                      className="fav-remove-x"
                      onClick={(e) => {
                        e.stopPropagation();
                        removeApp(app.path, activeFolder.id);
                      }}
                      title="Odebrat ze složky"
                    >
                      <X size={10} />
                    </button>
                    {app.iconDataUrl ? (
                      <img
                        className="fav-app-icon"
                        src={app.iconDataUrl}
                        alt={app.displayName}
                        draggable={false}
                      />
                    ) : (
                      <div className="desktop-icon-fallback">
                        <File size={18} />
                      </div>
                    )}
                    <span className="desktop-icon-label">{app.displayName}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        ) : (
          /* Main Favorites Bar: 2x2 iOS Mini Folders + Pinned Apps */
          <div className="fav-dock-grid">
            {dock.folders.map((folder) => (
              <div
                key={folder.id}
                className="fav-folder-tile"
                onClick={() => setOpenFolderId(folder.id)}
                title={`Otevřít složku ${folder.name} (${folder.apps.length})`}
              >
                <div className="fav-folder-box">
                  {[0, 1, 2, 3].map((slot) => {
                    const miniApp = folder.apps[slot];
                    return (
                      <div key={slot} className="fav-folder-mini-cell">
                        {miniApp?.iconDataUrl ? (
                          <img
                            src={miniApp.iconDataUrl}
                            alt=""
                            className="fav-folder-mini-img"
                            draggable={false}
                          />
                        ) : miniApp ? (
                          <File size={12} style={{ opacity: 0.7 }} />
                        ) : null}
                      </div>
                    );
                  })}
                </div>
                <span className="desktop-icon-label">{folder.name}</span>
              </div>
            ))}

            {dock.pinnedApps.map((app) => (
              <div
                key={app.path}
                className="fav-app-tile"
                title={app.displayName}
                onClick={() => launchApp(app.path)}
              >
                <button
                  className="fav-remove-x"
                  onClick={(e) => {
                    e.stopPropagation();
                    removeApp(app.path, null);
                  }}
                  title="Odepnout aplikaci"
                >
                  <X size={10} />
                </button>
                {app.iconDataUrl ? (
                  <img
                    className="fav-app-icon"
                    src={app.iconDataUrl}
                    alt={app.displayName}
                    draggable={false}
                  />
                ) : (
                  <div className="desktop-icon-fallback">
                    <File size={18} />
                  </div>
                )}
                <span className="desktop-icon-label">{app.displayName}</span>
              </div>
            ))}

            <button
              className="fav-add-tile"
              onClick={() => openPicker("root")}
              title="Připnout aplikaci (Notion, Blender, Hrot, Office...)"
            >
              <div className="fav-add-circle">
                <Plus size={18} />
              </div>
              <span className="desktop-icon-label" style={{ opacity: 0.75 }}>
                Přidat
              </span>
            </button>
          </div>
        )}
      </div>
    </PanelShell>
  );
};
