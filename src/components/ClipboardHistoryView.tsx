import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Check, Copy, Eraser, Pin, Trash2 } from "lucide-react";
import { ClipboardEntry, PanelConfig } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

export const ClipboardHistoryView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [entries, setEntries] = useState<ClipboardEntry[]>([]);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const load = () => {
    invoke<ClipboardEntry[]>("get_clipboard_history")
      .then(setEntries)
      .catch(() => {});
  };

  useEffect(() => {
    load();
    let unlisten: (() => void) | undefined;
    listen("clipboard-updated", load)
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleCopy = async (entry: ClipboardEntry) => {
    await invoke("copy_clipboard_item", { text: entry.text }).catch(() => {});
    setCopiedId(entry.id);
    setTimeout(() => setCopiedId((prev) => (prev === entry.id ? null : prev)), 1300);
  };

  const handlePin = async (id: string) => {
    const next = await invoke<ClipboardEntry[]>("toggle_pin_clipboard", { id }).catch(
      () => entries
    );
    setEntries(next);
  };

  const handleDelete = async (id: string) => {
    const next = await invoke<ClipboardEntry[]>("delete_clipboard_item", { id }).catch(
      () => entries
    );
    setEntries(next);
  };

  const handleClear = async () => {
    const next = await invoke<ClipboardEntry[]>("clear_clipboard_history").catch(
      () => entries
    );
    setEntries(next);
  };

  const sorted = [...entries].sort((a, b) => Number(b.pinned) - Number(a.pinned));

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
      headerActions={
        <button
          className="icon-btn"
          onClick={handleClear}
          title="Vymazat nepřipnutou historii"
        >
          <Eraser size={13} />
        </button>
      }
    >
      <div className="panel-body">
        {sorted.length === 0 ? (
          <div className="empty-dropzone">
            Zkopíruj libovolný text (`Ctrl+C`) a objeví se tady.
          </div>
        ) : (
          <div className="task-list">
            {sorted.map((item) => (
              <div
                key={item.id}
                className="clip-card"
                onClick={() => handleCopy(item)}
                title="Kliknutím zkopíruješ zpět do schránky"
              >
                <div className="clip-text">{item.text}</div>
                <div className="clip-actions">
                  {copiedId === item.id ? (
                    <Check size={13} color="#34d399" />
                  ) : (
                    <Copy size={12} style={{ opacity: 0.6 }} />
                  )}
                  <button
                    className="icon-btn"
                    onClick={(e) => {
                      e.stopPropagation();
                      handlePin(item.id);
                    }}
                    title={item.pinned ? "Odepnout" : "Připnout"}
                    style={{ color: item.pinned ? "#fbbf24" : undefined }}
                  >
                    <Pin size={12} />
                  </button>
                  <button
                    className="icon-btn danger"
                    onClick={(e) => {
                      e.stopPropagation();
                      handleDelete(item.id);
                    }}
                    title="Smazat"
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </PanelShell>
  );
};
