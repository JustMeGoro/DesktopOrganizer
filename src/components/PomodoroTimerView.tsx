import React, { useEffect, useState } from "react";
import { Pause, Play, RotateCcw } from "lucide-react";
import { PanelConfig } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

const PRESETS = [
  { label: "25 min", seconds: 25 * 60 },
  { label: "15 min", seconds: 15 * 60 },
  { label: "5 min", seconds: 5 * 60 },
];

export const PomodoroTimerView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [totalSeconds, setTotalSeconds] = useState(25 * 60);
  const [remaining, setRemaining] = useState(25 * 60);
  const [running, setRunning] = useState(false);

  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => {
      setRemaining((prev) => {
        if (prev <= 1) {
          setRunning(false);
          return 0;
        }
        return prev - 1;
      });
    }, 1000);
    return () => clearInterval(id);
  }, [running]);

  const selectPreset = (sec: number) => {
    setRunning(false);
    setTotalSeconds(sec);
    setRemaining(sec);
  };

  const mins = String(Math.floor(remaining / 60)).padStart(2, "0");
  const secs = String(remaining % 60).padStart(2, "0");
  const progress = totalSeconds > 0 ? remaining / totalSeconds : 0;
  const radius = 44;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - progress);

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
    >
      <div className="panel-body pomodoro-body">
        <div className="pomodoro-presets">
          {PRESETS.map((p) => (
            <button
              key={p.label}
              className={`seg-btn ${totalSeconds === p.seconds ? "active" : ""}`}
              onClick={() => selectPreset(p.seconds)}
            >
              {p.label}
            </button>
          ))}
        </div>

        <div className="pomodoro-ring-wrap">
          <svg width="104" height="104" viewBox="0 0 104 104">
            <circle
              cx="52"
              cy="52"
              r={radius}
              fill="none"
              stroke="rgba(255,255,255,0.12)"
              strokeWidth="6"
            />
            <circle
              cx="52"
              cy="52"
              r={radius}
              fill="none"
              stroke={remaining === 0 ? "#34d399" : "var(--accent, #38bdf8)"}
              strokeWidth="6"
              strokeLinecap="round"
              strokeDasharray={circumference}
              strokeDashoffset={dashOffset}
              transform="rotate(-90 52 52)"
              style={{ transition: "stroke-dashoffset 0.35s linear" }}
            />
          </svg>
          <div className="pomodoro-time">
            {remaining === 0 ? "Hotovo!" : `${mins}:${secs}`}
          </div>
        </div>

        <div className="media-controls-row">
          <button
            className="media-btn primary"
            onClick={() => {
              if (remaining === 0) setRemaining(totalSeconds);
              setRunning((r) => !r);
            }}
            title={running ? "Pozastavit" : "Spustit"}
          >
            {running ? <Pause size={16} /> : <Play size={16} />}
          </button>
          <button
            className="media-btn"
            onClick={() => {
              setRunning(false);
              setRemaining(totalSeconds);
            }}
            title="Resetovat"
          >
            <RotateCcw size={15} />
          </button>
        </div>
      </div>
    </PanelShell>
  );
};
