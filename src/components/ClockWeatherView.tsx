import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cloud, CloudRain, CloudSnow, MapPin, Moon, Sun } from "lucide-react";
import { PanelConfig, WeatherData } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

function WeatherIcon({ code, isDay }: { code: number; isDay: boolean }) {
  if (code === 0 || code === 1) {
    return isDay ? <Sun size={20} color="#fef08a" /> : <Moon size={20} color="#e2e8f0" />;
  }
  if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82) || code >= 95) {
    return <CloudRain size={20} color="#e0f2fe" />;
  }
  if (code >= 71 && code <= 77) {
    return <CloudSnow size={20} color="#f8fafc" />;
  }
  return <Cloud size={20} color="#f1f5f9" />;
}

export const ClockWeatherView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [now, setNow] = useState(() => new Date());
  const [weather, setWeather] = useState<WeatherData | null>(null);
  const [editingCity, setEditingCity] = useState(false);
  const [cityDraft, setCityDraft] = useState(panel.city || "Praha");

  useEffect(() => {
    const id = setInterval(() => setNow(new Date()), 15000);
    return () => clearInterval(id);
  }, []);

  const loadWeather = async (city: string) => {
    try {
      const data = await invoke<WeatherData>("get_weather", { city });
      setWeather(data);
    } catch {
      // keep previous or show fallback
    }
  };

  useEffect(() => {
    const city = panel.city || "Praha";
    loadWeather(city);
    const id = setInterval(() => loadWeather(city), 15 * 60 * 1000);
    return () => clearInterval(id);
  }, [panel.city]);

  const timeText = now.toLocaleTimeString("cs-CZ", {
    hour: "2-digit",
    minute: "2-digit",
  });
  const dateText = now.toLocaleDateString("cs-CZ", {
    weekday: "long",
    day: "numeric",
    month: "short",
  });

  const commitCity = async () => {
    setEditingCity(false);
    const trimmed = cityDraft.trim();
    if (trimmed && trimmed !== panel.city) {
      await onUpdatePanel({ ...panel, city: trimmed });
    }
  };

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
    >
      <div className="clock-weather-grid">
        <div className="clock-card">
          <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
            {now.getFullYear()}
          </div>
          <div className="clock-time">{timeText}</div>
          <div className="clock-date">{dateText}</div>
        </div>

        <div className={`weather-card ${weather && !weather.isDay ? "night" : ""}`}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <WeatherIcon code={weather?.weatherCode ?? 2} isDay={weather?.isDay ?? true} />
            <span style={{ fontSize: 11, opacity: 0.9 }}>
              {weather?.description ?? "Načítám..."}
            </span>
          </div>

          <div className="weather-temp">
            {weather ? `${Math.round(weather.temperatureC)}°C` : "--°"}
          </div>

          <div className="weather-meta">
            {editingCity ? (
              <input
                className="city-input"
                value={cityDraft}
                autoFocus
                onChange={(e) => setCityDraft(e.target.value)}
                onBlur={commitCity}
                onKeyDown={(e) => {
                  if (e.key === "Enter") commitCity();
                  if (e.key === "Escape") setEditingCity(false);
                }}
              />
            ) : (
              <span
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 4,
                  cursor: "pointer",
                }}
                title="Kliknutím změníš město"
                onClick={() => {
                  setCityDraft(panel.city || weather?.city || "Praha");
                  setEditingCity(true);
                }}
              >
                <MapPin size={11} />
                {weather?.city || panel.city || "Praha"}
              </span>
            )}
          </div>
        </div>
      </div>
    </PanelShell>
  );
};
