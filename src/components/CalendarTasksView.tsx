import React, { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Calendar as CalendarIcon,
  Check,
  ChevronLeft,
  ChevronRight,
  MapPin,
  Plus,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { AppSettingsPayload, CalendarEvent, PanelConfig, TaskItem } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

const DAY_NAMES = ["Po", "Út", "St", "Čt", "Pá", "So", "Ne"];
const ACCENTS = ["#38bdf8", "#a78bfa", "#34d399", "#fbbf24", "#f472b6"];

function toIsoDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function startOfWeek(d: Date): Date {
  const copy = new Date(d);
  const day = copy.getDay();
  const diff = (day === 0 ? -6 : 1) - day;
  copy.setDate(copy.getDate() + diff);
  copy.setHours(0, 0, 0, 0);
  return copy;
}

export const CalendarTasksView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [selectedDate, setSelectedDate] = useState(() => new Date());
  const [tasks, setTasks] = useState<TaskItem[]>([]);
  const [gcalEvents, setGcalEvents] = useState<CalendarEvent[]>([]);
  const [hasGoogleCal, setHasGoogleCal] = useState(false);
  const [loadingCal, setLoadingCal] = useState(false);
  const [calError, setCalError] = useState<string | null>(null);
  const [newTaskTitle, setNewTaskTitle] = useState("");

  const loadGoogleCalendar = async () => {
    setLoadingCal(true);
    setCalError(null);
    try {
      const cfg = await invoke<AppSettingsPayload>("get_app_settings");
      const url = (cfg.settings.googleCalendarIcsUrl || "").trim();
      setHasGoogleCal(url.length > 0);
      if (url.length > 0) {
        const events = await invoke<CalendarEvent[]>("get_calendar_events");
        setGcalEvents(events);
      } else {
        setGcalEvents([]);
      }
    } catch (err) {
      setCalError(String(err));
    } finally {
      setLoadingCal(false);
    }
  };

  useEffect(() => {
    invoke<TaskItem[]>("get_tasks")
      .then(setTasks)
      .catch(() => {});

    loadGoogleCalendar();
    const timer = setInterval(loadGoogleCalendar, 15 * 60 * 1000);

    let unlisten: (() => void) | undefined;
    listen("settings-updated", () => {
      loadGoogleCalendar();
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      clearInterval(timer);
      if (unlisten) unlisten();
    };
  }, []);

  const persistTasks = async (next: TaskItem[]) => {
    setTasks(next);
    try {
      await invoke("save_tasks", { tasks: next });
    } catch {
      // ignore outside tauri
    }
  };

  const weekDays = useMemo(() => {
    const start = startOfWeek(selectedDate);
    return Array.from({ length: 7 }, (_, i) => {
      const d = new Date(start);
      d.setDate(start.getDate() + i);
      return d;
    });
  }, [selectedDate]);

  const busyDates = useMemo(() => {
    const set = new Set<string>();
    for (const ev of gcalEvents) set.add(ev.date);
    for (const t of tasks) if (!t.completed) set.add(t.date);
    return set;
  }, [gcalEvents, tasks]);

  const selectedIso = toIsoDate(selectedDate);
  const dayEvents = useMemo(
    () => gcalEvents.filter((e) => e.date === selectedIso),
    [gcalEvents, selectedIso]
  );
  const dayTasks = useMemo(
    () => tasks.filter((t) => t.date === selectedIso),
    [tasks, selectedIso]
  );

  const shiftWeek = (deltaDays: number) => {
    const next = new Date(selectedDate);
    next.setDate(next.getDate() + deltaDays);
    setSelectedDate(next);
  };

  const handleAddTask = async () => {
    const title = newTaskTitle.trim();
    if (!title) return;
    const item: TaskItem = {
      id: `${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
      title,
      date: selectedIso,
      timeRange: "Dnes",
      completed: false,
      accent: ACCENTS[tasks.length % ACCENTS.length],
    };
    setNewTaskTitle("");
    await persistTasks([...tasks, item]);
  };

  const toggleTask = async (id: string) => {
    await persistTasks(
      tasks.map((t) => (t.id === id ? { ...t, completed: !t.completed } : t))
    );
  };

  const removeTask = async (id: string) => {
    await persistTasks(tasks.filter((t) => t.id !== id));
  };

  const monthHeader = selectedDate.toLocaleDateString("cs-CZ", {
    month: "long",
    year: "numeric",
  });

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
      headerActions={
        <>
          <button
            className="icon-btn"
            onClick={loadGoogleCalendar}
            title="Synchronizovat Google Kalendář"
          >
            <RefreshCw size={12} className={loadingCal ? "spin" : ""} />
          </button>
          <button
            className="icon-btn"
            onClick={() => shiftWeek(-7)}
            title="Předchozí týden"
          >
            <ChevronLeft size={14} />
          </button>
          <button
            className="icon-btn"
            onClick={() => shiftWeek(7)}
            title="Další týden"
          >
            <ChevronRight size={14} />
          </button>
        </>
      }
    >
      <div className="panel-body" style={{ display: "flex", flexDirection: "column" }}>
        <div
          style={{
            fontSize: 11.5,
            color: "var(--text-secondary)",
            textTransform: "capitalize",
            marginBottom: 8,
            display: "flex",
            justifyContent: "space-between",
          }}
        >
          <span>{monthHeader}</span>
          <span
            style={{ cursor: "pointer", color: "#93c5fd" }}
            onClick={() => setSelectedDate(new Date())}
          >
            Dnes
          </span>
        </div>

        <div className="cal-week-strip">
          {weekDays.map((d, idx) => {
            const iso = toIsoDate(d);
            const isSelected = iso === selectedIso;
            const hasActivity = busyDates.has(iso);
            return (
              <button
                key={iso}
                className={`cal-day-pill ${isSelected ? "selected" : ""}`}
                onClick={() => setSelectedDate(d)}
              >
                <span className="cal-day-name">{DAY_NAMES[idx]}</span>
                <span className="cal-day-num">{d.getDate()}</span>
                <span
                  className="cal-activity-dot"
                  style={{ opacity: hasActivity ? 1 : 0 }}
                />
              </button>
            );
          })}
        </div>

        {calError && (
          <div className="gcal-error-banner" title={calError}>
            Nepodařilo se načíst Google Kalendář (zkontroluj iCal odkaz v Nastavení).
          </div>
        )}

        <div className="task-list" style={{ flex: 1, overflowY: "auto" }}>
          {dayEvents.map((ev) => (
            <div key={ev.id} className="task-card gcal-card">
              <span className="task-bar" style={{ backgroundColor: "#4285f4" }} />
              <div className="task-content">
                <div className="task-title">{ev.title}</div>
                <div className="task-time" style={{ display: "flex", alignItems: "center", gap: 6 }}>
                  <span>{ev.timeRange}</span>
                  {ev.location && (
                    <span style={{ display: "inline-flex", alignItems: "center", gap: 2, opacity: 0.85 }}>
                      <MapPin size={10} /> {ev.location}
                    </span>
                  )}
                </div>
              </div>
              <span className="gcal-badge">Google</span>
            </div>
          ))}

          {dayTasks.map((task) => (
            <div
              key={task.id}
              className={`task-card ${task.completed ? "done" : ""}`}
              onClick={() => toggleTask(task.id)}
            >
              <span
                className="task-bar"
                style={{ backgroundColor: task.accent }}
              />
              <div className="task-content">
                <div className="task-title">{task.title}</div>
                <div className="task-time">{task.timeRange}</div>
              </div>
              {task.completed && <Check size={14} color="#34d399" />}
              <button
                className="icon-btn danger"
                onClick={(e) => {
                  e.stopPropagation();
                  removeTask(task.id);
                }}
                title="Smazat úkol"
              >
                <Trash2 size={12} />
              </button>
            </div>
          ))}

          {dayEvents.length === 0 && dayTasks.length === 0 && (
            <div className="empty-dropzone" style={{ minHeight: 74 }}>
              <div>Žádné události ani úkoly na tento den</div>
              {!hasGoogleCal && (
                <button
                  className="gcal-connect-btn"
                  onClick={() => invoke("open_settings_cmd").catch(() => {})}
                >
                  <CalendarIcon size={12} /> Připojit Google Kalendář
                </button>
              )}
            </div>
          )}
        </div>

        <div className="task-add-row">
          <input
            className="task-input"
            placeholder="Přidat nový úkol..."
            value={newTaskTitle}
            onChange={(e) => setNewTaskTitle(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") handleAddTask();
            }}
          />
          <button
            className="task-add-btn"
            onClick={handleAddTask}
            title="Přidat úkol"
          >
            <Plus size={16} />
          </button>
        </div>
      </div>
    </PanelShell>
  );
};
