import React, { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { GraduationCap, Image as ImageIcon, List, Table2 } from "lucide-react";
import { AppSettingsPayload, PanelConfig } from "../types";
import { usePanelActive } from "../hooks/usePanelActive";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

interface PeriodTime {
  period: number;
  start: string;
  end: string;
}

interface LessonSlot {
  period: number;
  subject: string;
  short: string;
  room: string;
  teacher: string;
  group?: string;
  color: string;
}

const DAY_KEYS = ["Po", "Út", "St", "Čt", "Pá"] as const;

const PERIODS: PeriodTime[] = [
  { period: 0, start: "07:00", end: "07:45" },
  { period: 1, start: "07:50", end: "08:35" },
  { period: 2, start: "08:45", end: "09:30" },
  { period: 3, start: "09:50", end: "10:35" },
  { period: 4, start: "10:45", end: "11:30" },
  { period: 5, start: "11:40", end: "12:25" },
  { period: 6, start: "12:30", end: "13:15" },
  { period: 7, start: "13:20", end: "14:05" },
  { period: 8, start: "14:10", end: "14:55" },
];

// Real user timetable (0.–8. hodina, Po–Pá)
const USER_SCHEDULE: Record<number, LessonSlot[]> = {
  0: [
    { period: 1, subject: "Matematika", short: "M", room: "260", teacher: "Nvá", color: "#60a5fa" },
    { period: 2, subject: "Matematika", short: "M", room: "260", teacher: "Nvá", color: "#60a5fa" },
    { period: 3, subject: "Anglický jazyk", short: "A", room: "161", teacher: "Zgz", group: "A1a", color: "#34d399" },
    { period: 4, subject: "GPC", short: "GPC", room: "315", teacher: "Sla", group: "A1a", color: "#38bdf8" },
    { period: 5, subject: "Český jazyk", short: "Č", room: "433", teacher: "Sze", color: "#a78bfa" },
    { period: 6, subject: "Český jazyk", short: "Č", room: "433", teacher: "Sze", color: "#a78bfa" },
    { period: 8, subject: "APC", short: "APC", room: "411", teacher: "Jan", color: "#fbbf24" },
  ],
  1: [
    { period: 1, subject: "Programování", short: "PRG", room: "316", teacher: "Fjt", group: "A1a", color: "#38bdf8" },
    { period: 2, subject: "Programování", short: "PRG", room: "316", teacher: "Fjt", group: "A1a", color: "#38bdf8" },
    { period: 3, subject: "MAP", short: "MAP", room: "411", teacher: "Fjt", color: "#818cf8" },
    { period: 4, subject: "MAP", short: "MAP", room: "411", teacher: "Fjt", color: "#818cf8" },
    { period: 5, subject: "Databáze", short: "DTB", room: "411", teacher: "Val", color: "#2dd4bf" },
    { period: 6, subject: "KBP", short: "KBP", room: "504", teacher: "Ruš", group: "A1a", color: "#f472b6" },
    { period: 7, subject: "KBP", short: "KBP", room: "504", teacher: "Ruš", group: "A1a", color: "#f472b6" },
  ],
  2: [
    { period: 0, subject: "PT", short: "PT", room: "504", teacher: "Val", group: "A1a", color: "#fb923c" },
    { period: 1, subject: "PT", short: "PT", room: "504", teacher: "Val", group: "A1a", color: "#fb923c" },
    { period: 2, subject: "PT", short: "PT", room: "504", teacher: "Val", group: "A1a", color: "#fb923c" },
    { period: 3, subject: "Databáze", short: "DTB", room: "315", teacher: "Val", group: "A1a", color: "#2dd4bf" },
    { period: 4, subject: "Tělesná výchova", short: "TV", room: "048", teacher: "Fun", group: "A1a", color: "#4ade80" },
    { period: 5, subject: "Matematika", short: "M", room: "260", teacher: "Nvá", color: "#60a5fa" },
    { period: 6, subject: "TEA", short: "TEA", room: "532", teacher: "Kle", group: "A1a", color: "#c084fc" },
    { period: 8, subject: "Anglický jazyk", short: "A", room: "163", teacher: "Zgz", group: "A1a", color: "#34d399" },
  ],
  3: [
    { period: 1, subject: "Český jazyk", short: "Č", room: "433", teacher: "Sze", group: "Sk1", color: "#a78bfa" },
    { period: 2, subject: "Matematika", short: "M", room: "321", teacher: "Nvá", group: "Sk1", color: "#60a5fa" },
    { period: 3, subject: "Programování", short: "PRG", room: "316", teacher: "Fjt", group: "A1a", color: "#38bdf8" },
    { period: 4, subject: "GPC", short: "GPC", room: "315", teacher: "Sla", group: "A1a", color: "#38bdf8" },
    { period: 5, subject: "Anglický jazyk", short: "A", room: "163", teacher: "Zgz / NS", group: "A1a", color: "#34d399" },
  ],
  4: [
    { period: 1, subject: "Český jazyk", short: "Č", room: "433", teacher: "Sze", color: "#a78bfa" },
    { period: 2, subject: "Tělesná výchova", short: "TV", room: "048", teacher: "Fun", group: "A1a", color: "#4ade80" },
    { period: 3, subject: "Anglický jazyk", short: "A", room: "163", teacher: "Zgz", group: "A1a", color: "#34d399" },
    { period: 4, subject: "PT", short: "PT", room: "411", teacher: "Val", color: "#fb923c" },
    { period: 5, subject: "APC", short: "APC", room: "411", teacher: "Jan", color: "#fbbf24" },
    { period: 6, subject: "TEA", short: "TEA", room: "532", teacher: "Kle", group: "A1a", color: "#c084fc" },
  ],
};

function toMinutes(hhmm: string): number {
  const [h, m] = hhmm.split(":").map(Number);
  return h * 60 + m;
}

function periodTime(periodNum: number): PeriodTime {
  return (
    PERIODS.find((p) => p.period === periodNum) || {
      period: periodNum,
      start: "07:50",
      end: "08:35",
    }
  );
}

export const SchoolScheduleView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [now, setNow] = useState(() => new Date());
  const [displayMode, setDisplayMode] = useState<"interactive" | "image">("interactive");
  const [imageDataUrl, setImageDataUrl] = useState<string | null>(null);
  const isActive = usePanelActive();

  const isWeekday = now.getDay() >= 1 && now.getDay() <= 5;
  const todayIdx = useMemo(() => {
    const d = now.getDay();
    return d >= 1 && d <= 5 ? d - 1 : 0;
  }, [now]);

  const [selectedDay, setSelectedDay] = useState<number>(todayIdx);

  const loadSchedulePrefs = async () => {
    try {
      const cfg = await invoke<AppSettingsPayload>("get_app_settings");
      const mode = cfg.settings.scheduleDisplayMode === "image" ? "image" : "interactive";
      setDisplayMode(mode);
      const img = await invoke<string | null>("get_schedule_image_data_url");
      setImageDataUrl(img);
    } catch {
      // ignore outside tauri
    }
  };

  useEffect(() => {
    loadSchedulePrefs();

    let unlisten: (() => void) | undefined;
    listen("settings-updated", () => {
      loadSchedulePrefs();
    })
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
    const syncTime = () => {
      const next = new Date();
      setNow((prev) =>
        prev.getMinutes() === next.getMinutes() && prev.getHours() === next.getHours()
          ? prev
          : next
      );
    };
    syncTime();
    const id = setInterval(syncTime, 30000);
    return () => clearInterval(id);
  }, [isActive]);

  const isWide = panel.viewMode === "grid";
  const showingPhoto = displayMode === "image" && Boolean(imageDataUrl);
  const nowMins = now.getHours() * 60 + now.getMinutes();

  const todayLessons = USER_SCHEDULE[todayIdx] || [];
  const activeLesson = isWeekday
    ? todayLessons.find((l) => {
        const pt = periodTime(l.period);
        return nowMins >= toMinutes(pt.start) && nowMins < toMinutes(pt.end);
      })
    : undefined;
  const nextLesson = isWeekday
    ? todayLessons.find((l) => toMinutes(periodTime(l.period).start) > nowMins)
    : undefined;

  const selectedLessons = USER_SCHEDULE[selectedDay] || [];

  const handleToggleLayout = async () => {
    const nextMode = isWide ? "list" : "grid";
    const nextW = nextMode === "grid" ? 860 : 340;
    const nextH = nextMode === "grid" ? 310 : 410;
    try {
      await getCurrentWindow().setSize(new LogicalSize(nextW, nextH));
    } catch {
      // ignore outside tauri
    }
    await onUpdatePanel({
      ...panel,
      viewMode: nextMode,
      width: nextW,
      height: nextH,
      collapsed: false,
    });
  };

  const headerStatusBadge = activeLesson ? (
    <span className="schedule-header-pill active">
      <GraduationCap size={12} />
      <span>
        <b>{activeLesson.short}</b> ({activeLesson.room} · {activeLesson.teacher}) • zbývá{" "}
        {toMinutes(periodTime(activeLesson.period).end) - nowMins} min
      </span>
    </span>
  ) : nextLesson ? (
    <span className="schedule-header-pill">
      <GraduationCap size={12} />
      <span>
        Další: <b>{nextLesson.short}</b> ({nextLesson.room}) v{" "}
        {periodTime(nextLesson.period).start}
      </span>
    </span>
  ) : null;

  return (
    <PanelShell
      panel={panel}
      headerBadge={headerStatusBadge}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
      headerActions={
        <>
          {imageDataUrl && (
            <button
              className="icon-btn"
              onClick={() =>
                setDisplayMode((m) => (m === "image" ? "interactive" : "image"))
              }
              title={
                showingPhoto
                  ? "Přepnout na interaktivní rozvrh"
                  : "Zobrazit nahranou fotku rozvrhu"
              }
            >
              <ImageIcon size={13} color={showingPhoto ? "#38bdf8" : undefined} />
            </button>
          )}
          {!showingPhoto && (
            <button
              className="icon-btn"
              onClick={handleToggleLayout}
              title={
                isWide
                  ? "Přepnout na svislý denní přehled"
                  : "Přepnout na široký týdenní rozvrh"
              }
            >
              {isWide ? <List size={14} /> : <Table2 size={14} />}
            </button>
          )}
        </>
      }
    >
      <div
        className="panel-body"
        style={{
          display: "flex",
          flexDirection: "column",
          gap: 6,
          padding: showingPhoto ? "6px" : isWide ? "6px 8px 8px" : "8px 10px",
          overflow: showingPhoto || isWide ? "hidden" : "auto",
        }}
      >
        {showingPhoto && imageDataUrl ? (
          <div className="schedule-photo-wrap">
            <img
              className="schedule-photo-img"
              src={imageDataUrl}
              alt="Rozvrh hodin"
              draggable={false}
            />
          </div>
        ) : isWide ? (
          <div className="timetable-wrap">
            <table className="timetable-grid">
              <thead>
                <tr>
                  <th className="timetable-corner">Den</th>
                  {PERIODS.map((p) => {
                    const isCurrentCol =
                      isWeekday &&
                      nowMins >= toMinutes(p.start) &&
                      nowMins < toMinutes(p.end);
                    return (
                      <th
                        key={p.period}
                        className={isCurrentCol ? "timetable-col-now" : ""}
                      >
                        <div className="tt-period-num">{p.period}</div>
                        <div className="tt-period-time">
                          {p.start}–{p.end}
                        </div>
                      </th>
                    );
                  })}
                </tr>
              </thead>
              <tbody>
                {DAY_KEYS.map((dayLabel, dayIdx) => {
                  const isTodayRow = isWeekday && dayIdx === todayIdx;
                  const rowLessons = USER_SCHEDULE[dayIdx] || [];
                  return (
                    <tr
                      key={dayLabel}
                      className={isTodayRow ? "timetable-row-today" : ""}
                    >
                      <td className="timetable-day-cell">{dayLabel}</td>
                      {PERIODS.map((p) => {
                        const lesson = rowLessons.find(
                          (l) => l.period === p.period
                        );
                        const isNowCell =
                          isTodayRow && activeLesson?.period === p.period;
                        const isPastCell =
                          isTodayRow && nowMins >= toMinutes(p.end);

                        return (
                          <td key={p.period} className="timetable-cell">
                            {lesson ? (
                              <div
                                className={`tt-lesson-chip ${isNowCell ? "now" : ""} ${
                                  isPastCell ? "past" : ""
                                }`}
                                style={{
                                  borderLeftColor: lesson.color,
                                }}
                                title={`${lesson.subject} (${p.start}–${p.end}) • uč. ${lesson.room} • ${lesson.teacher}${lesson.group ? ` [${lesson.group}]` : ""}`}
                              >
                                <div className="tt-lesson-top">
                                  <span className="tt-lesson-subj">
                                    {lesson.short}
                                  </span>
                                  <span className="tt-lesson-room">
                                    {lesson.room}
                                  </span>
                                </div>
                                <div className="tt-lesson-teacher">
                                  {lesson.teacher}
                                </div>
                              </div>
                            ) : (
                              <div className="tt-lesson-empty">—</div>
                            )}
                          </td>
                        );
                      })}
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        ) : (
          <>
            <div className="schedule-day-tabs">
              {DAY_KEYS.map((label, i) => (
                <button
                  key={label}
                  className={`seg-btn ${selectedDay === i ? "active" : ""}`}
                  style={{ flex: 1 }}
                  onClick={() => setSelectedDay(i)}
                >
                  {label}
                </button>
              ))}
            </div>

            <div className="task-list" style={{ flex: 1, overflowY: "auto" }}>
              {selectedLessons.map((l) => {
                const pt = periodTime(l.period);
                const isViewingToday = isWeekday && selectedDay === todayIdx;
                const isNow =
                  isViewingToday && activeLesson?.period === l.period;
                const isPast = isViewingToday && nowMins >= toMinutes(pt.end);
                return (
                  <div
                    key={l.period}
                    className={`task-card ${isNow ? "lesson-active" : ""} ${
                      isPast ? "done" : ""
                    }`}
                    style={{ cursor: "default" }}
                  >
                    <span className="lesson-period">{l.period}.</span>
                    <span
                      className="task-bar"
                      style={{ backgroundColor: l.color }}
                    />
                    <div className="task-content">
                      <div className="task-title">
                        {l.subject}{" "}
                        {l.group && (
                          <span style={{ fontSize: 10.5, opacity: 0.65 }}>
                            ({l.group})
                          </span>
                        )}
                      </div>
                      <div className="task-time">
                        {pt.start}–{pt.end} • uč. {l.room} • {l.teacher}
                      </div>
                    </div>
                    {isNow && <span className="gcal-badge">Teď</span>}
                  </div>
                );
              })}
            </div>
          </>
        )}
      </div>
    </PanelShell>
  );
};
