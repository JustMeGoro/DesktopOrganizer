import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { File, Folder, RefreshCw } from "lucide-react";
import { FileEntry, PanelConfig } from "../types";
import { usePanelActive } from "../hooks/usePanelActive";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

export const RecentItemsView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [items, setItems] = useState<FileEntry[]>([]);
  const isActive = usePanelActive();

  const load = () => {
    invoke<FileEntry[]>("get_recent_items").then(setItems).catch(() => {});
  };

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen("recent-updated", load)
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    if (!isActive) return;
    load();
    const timer = setInterval(load, 45000);
    return () => clearInterval(timer);
  }, [isActive]);

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
      headerActions={
        <button className="icon-btn" onClick={load} title="Obnovit">
          <RefreshCw size={12} />
        </button>
      }
    >
      <div className="panel-body">
        {items.length === 0 ? (
          <div className="empty-dropzone">Zatím žádné nedávné položky</div>
        ) : (
          <div className="recent-list">
            {items.map((item) => (
              <div
                key={item.path}
                className="recent-row"
                title={item.path}
                onDoubleClick={() =>
                  invoke("open_file_path", { path: item.path }).catch(() => {})
                }
                onClick={() =>
                  invoke("open_file_path", { path: item.path }).catch(() => {})
                }
              >
                {item.iconDataUrl ? (
                  <img
                    className="portal-mini-icon"
                    src={item.iconDataUrl}
                    alt=""
                    draggable={false}
                  />
                ) : item.isDir ? (
                  <Folder size={16} color="#fbbf24" />
                ) : (
                  <File size={16} color="#93c5fd" />
                )}
                <div className="recent-text">
                  <div className="recent-name">{item.displayName}</div>
                  <div className="recent-type">{item.fileType}</div>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </PanelShell>
  );
};
