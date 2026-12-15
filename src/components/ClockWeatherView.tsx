import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Cloud,
  CloudFog,
  CloudLightning,
  CloudMoon,
  CloudRain,
  CloudSnow,
  CloudSun,
  MapPin,
  Moon,
  Sun,
} from "lucide-react";
import { PanelConfig, WeatherData } from "../types";
import { usePanelActive } from "../hooks/usePanelActive";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

function WeatherIcon({ code, isDay }: { code: number; isDay: boolean }) {
  if (code === 0 || code === 1) {
    return isDay ? <Sun color="#fde047" /> : <Moon color="#e2e8f0" />;
  }
  if (code === 2) {
    return isDay ? <CloudSun color="#fde68a" /> : <CloudMoon color="#cbd5e1" />;
  }
  if (code === 45 || code === 48) {
    return <CloudFog color="#cbd5e1" />;
  }
  if (code >= 95) {
    return <CloudLightning color="#fbbf24" />;
  }
  if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82)) {
    return <CloudRain color="#7dd3fc" />;
  }
  if (code >= 71 && code <= 77) {
    return <CloudSnow color="#f8fafc" />;
  }
  return <Cloud color="#e2e8f0" />;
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
  const isActive = usePanelActive();

  useEffect(() => {
    if (!isActive) return;
    const syncClock = () => {
      const next = new Date();
      setNow((prev) =>
        prev.getMinutes() === next.getMinutes() && prev.getHours() === next.getHours()
          ? prev
          : next
      );
    };
    syncClock();
    const id = setInterval(syncClock, 15000);
    return () => clearInterval(id);
  }, [isActive]);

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
          <div className="clock-year">{now.getFullYear()}</div>
          <div className="clock-time">{timeText}</div>
          <div className="clock-date" title={dateText}>
            {dateText}
          </div>
        </div>

        <div className={`weather-card ${weather && !weather.isDay ? "night" : ""}`}>
          <div className="weather-info">
            <div className="weather-temp">
              {weather ? `${Math.round(weather.temperatureC)}°C` : "--°"}
            </div>
            <div
              className="weather-desc"
              title={weather?.description ?? "Načítám..."}
            >
              {weather?.description ?? "Načítám..."}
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
                <button
                  type="button"
                  className="weather-city-btn"
                  title="Kliknutím změníš město"
                  onClick={() => {
                    setCityDraft(panel.city || weather?.city || "Praha");
                    setEditingCity(true);
                  }}
                >
                  <MapPin />
                  <span>{weather?.city || panel.city || "Praha"}</span>
                </button>
              )}
            </div>
          </div>

          <div className="weather-icon-wrap" aria-hidden="true">
            <WeatherIcon
              code={weather?.weatherCode ?? 2}
              isDay={weather?.isDay ?? true}
            />
          </div>
        </div>
      </div>
    </PanelShell>
  );
};
