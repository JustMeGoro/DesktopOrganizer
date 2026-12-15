import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Pin, Plus, StickyNote, Trash2, ListChecks } from "lucide-react";
import { NotesStatePayload, PanelConfig, ReminderItem } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

export const StickyNotesView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [mode, setMode] = useState<"reminders" | "note">("reminders");
  const [reminders, setReminders] = useState<ReminderItem[]>([]);
  const [noteText, setNoteText] = useState("");
  const [draft, setDraft] = useState("");

  useEffect(() => {
    invoke<NotesStatePayload>("get_notes_state")
      .then((res) => {
        setReminders(res.reminders || []);
        setNoteText(res.noteText || "");
      })
      .catch(() => {});
  }, []);

  const persist = (nextReminders: ReminderItem[], nextNote: string) => {
    setReminders(nextReminders);
    setNoteText(nextNote);
    invoke("save_notes_state", {
      reminders: nextReminders,
      noteText: nextNote,
    }).catch(() => {});
  };

  const addReminder = () => {
    const text = draft.trim();
    if (!text) return;
    const item: ReminderItem = {
      id: `${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
      text,
      completed: false,
      pinned: false,
    };
    setDraft("");
    persist([item, ...reminders], noteText);
  };

  const toggleComplete = (id: string) => {
    persist(
      reminders.map((r) =>
        r.id === id ? { ...r, completed: !r.completed } : r
      ),
      noteText
    );
  };

  const togglePin = (id: string) => {
    const next = reminders
      .map((r) => (r.id === id ? { ...r, pinned: !r.pinned } : r))
      .sort((a, b) => Number(b.pinned) - Number(a.pinned));
    persist(next, noteText);
  };

  const removeReminder = (id: string) => {
    persist(
      reminders.filter((r) => r.id !== id),
      noteText
    );
  };

  const sortedReminders = [...reminders].sort(
    (a, b) =>
      Number(a.completed) - Number(b.completed) ||
      Number(b.pinned) - Number(a.pinned)
  );

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
      headerActions={
        <>
          <button
            className="icon-btn"
            onClick={() => setMode(mode === "reminders" ? "note" : "reminders")}
            title={
              mode === "reminders"
                ? "Přepnout na volnou poznámku"
                : "Přepnout na připomínky"
            }
          >
            {mode === "reminders" ? (
              <StickyNote size={13} />
            ) : (
              <ListChecks size={13} />
            )}
          </button>
        </>
      }
    >
      <div className="panel-body" style={{ display: "flex", flexDirection: "column" }}>
        {mode === "reminders" ? (
          <>
            <div className="task-list" style={{ flex: 1, overflowY: "auto" }}>
              {sortedReminders.length === 0 ? (
                <div className="empty-dropzone" style={{ minHeight: 80 }}>
                  Žádné připomínky — napiš první dole
                </div>
              ) : (
                sortedReminders.map((item) => (
                  <div
                    key={item.id}
                    className={`task-card ${item.completed ? "done" : ""}`}
                    onClick={() => toggleComplete(item.id)}
                  >
                    <span
                      className="reminder-check"
                      style={{
                        borderColor: item.completed ? "#34d399" : "rgba(255,255,255,0.3)",
                        background: item.completed ? "rgba(52,211,153,0.22)" : "transparent",
                      }}
                    >
                      {item.completed && <Check size={11} color="#34d399" />}
                    </span>
                    <div className="task-content">
                      <div className="task-title" style={{ whiteSpace: "normal" }}>
                        {item.text}
                      </div>
                    </div>
                    <button
                      className="icon-btn"
                      onClick={(e) => {
                        e.stopPropagation();
                        togglePin(item.id);
                      }}
                      title={item.pinned ? "Odepnout" : "Připnout nahoru"}
                      style={{ color: item.pinned ? "#fbbf24" : undefined }}
                    >
                      <Pin size={12} />
                    </button>
                    <button
                      className="icon-btn danger"
                      onClick={(e) => {
                        e.stopPropagation();
                        removeReminder(item.id);
                      }}
                      title="Smazat"
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                ))
              )}
            </div>

            <div className="task-add-row">
              <input
                className="task-input"
                placeholder="Přidat připomínku bez data..."
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") addReminder();
                }}
              />
              <button className="task-add-btn" onClick={addReminder} title="Přidat">
                <Plus size={16} />
              </button>
            </div>
          </>
        ) : (
          <textarea
            className="sticky-textarea"
            placeholder="Volné poznámky... (automaticky se ukládají)"
            value={noteText}
            onChange={(e) => persist(reminders, e.target.value)}
          />
        )}
      </div>
    </PanelShell>
  );
};
