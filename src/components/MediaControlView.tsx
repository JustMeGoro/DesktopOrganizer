import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Disc3,
  ExternalLink,
  Music2,
  Pause,
  Play,
  SkipBack,
  SkipForward,
} from "lucide-react";
import { MediaInfo, PanelConfig } from "../types";
import { usePanelActive } from "../hooks/usePanelActive";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

function getSourceTheme(sourceApp: string, sourceLabel: string) {
  const s = `${sourceApp} ${sourceLabel}`.toLowerCase();
  if (s.includes("spotify")) {
    return {
      cls: "src-spotify",
      dot: "#22c55e",
      label: sourceLabel || "Spotify",
    };
  }
  if (s.includes("youtube") || s.includes("chrome") || s.includes("edge") || s.includes("firefox")) {
    return {
      cls: "src-video",
      dot: "#fb7185",
      label: sourceLabel || "Prohlížeč",
    };
  }
  return {
    cls: "src-default",
    dot: "var(--accent)",
    label: sourceLabel || "Média",
  };
}

export const MediaControlView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [media, setMedia] = useState<MediaInfo | null>(null);
  const isActive = usePanelActive();
  const isPlaying = Boolean(media?.available && media?.isPlaying);

  const load = () => {
    invoke<MediaInfo>("get_media_info")
      .then((next) => {
        setMedia((prev) => {
          if (
            prev &&
            prev.available === next.available &&
            prev.isPlaying === next.isPlaying &&
            prev.title === next.title &&
            prev.artist === next.artist &&
            prev.album === next.album &&
            prev.sourceApp === next.sourceApp &&
            prev.sourceLabel === next.sourceLabel
          ) {
            return prev;
          }
          return next;
        });
      })
      .catch(() => {});
  };

  useEffect(() => {
    if (!isActive) return;
    load();
    // Poll every 3s while playing, relax to 5s when idle/paused
    const id = setInterval(load, isPlaying ? 3000 : 5000);
    return () => clearInterval(id);
  }, [isActive, isPlaying]);

  const trigger = async (action: "play_pause" | "next" | "previous") => {
    await invoke("media_action", { action }).catch(() => {});
    setTimeout(load, 220);
  };

  const openSource = () => {
    invoke("open_media_source_cmd", {
      sourceApp: media?.sourceApp || "",
    }).catch(() => {});
  };

  const srcTheme = getSourceTheme(
    media?.sourceApp || "",
    media?.sourceLabel || ""
  );

  const headerStatusBadge = media?.available ? (
    <button
      type="button"
      className="media-header-pill"
      onClick={openSource}
      title={`Otevřít ${srcTheme.label}`}
    >
      <span
        className={`media-live-dot ${media.isPlaying ? "playing" : ""}`}
        style={{ backgroundColor: srcTheme.dot }}
      />
      <span>{srcTheme.label}</span>
      <ExternalLink size={10} />
    </button>
  ) : null;

  return (
    <PanelShell
      panel={panel}
      headerBadge={headerStatusBadge}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
    >
      <div className="panel-body media-body">
        {!media || !media.available ? (
          <div className="media-idle-card">
            <div className="media-idle-icon">
              <Music2 size={18} />
            </div>
            <div className="media-idle-text">
              <div className="media-idle-title">Nic právě nehraje</div>
              <div className="media-idle-sub">Spotify • YouTube • Média</div>
            </div>
          </div>
        ) : (
          <div className={`media-player-card ${srcTheme.cls} ${media.isPlaying ? "is-playing" : ""}`}>
            <div className="media-track-section">
              <button
                type="button"
                className={`media-art-box ${srcTheme.cls}`}
                onClick={openSource}
                title={`Přejít do ${srcTheme.label}`}
              >
                {media.isPlaying ? (
                  <div className="media-eq" aria-hidden="true">
                    <span />
                    <span />
                    <span />
                  </div>
                ) : (
                  <Disc3 className="media-disc-icon" />
                )}
              </button>

              <div className="media-track-meta">
                <div className="media-title" title={media.title}>
                  {media.title || "Bez názvu"}
                </div>
                <div
                  className="media-artist"
                  title={media.artist || media.album || srcTheme.label}
                >
                  {media.artist || media.album || srcTheme.label}
                </div>
                {media.album &&
                  media.album !== media.title &&
                  media.album !== media.artist && (
                    <div className="media-album" title={media.album}>
                      {media.album}
                    </div>
                  )}
              </div>
            </div>

            <div className={`media-wave-bar ${media.isPlaying ? "playing" : ""}`}>
              <div className="media-wave-fill" />
            </div>

            <div className="media-controls-row">
              <button
                type="button"
                className="media-btn"
                onClick={() => trigger("previous")}
                title="Předchozí skladba"
              >
                <SkipBack />
              </button>
              <button
                type="button"
                className="media-btn primary"
                onClick={() => trigger("play_pause")}
                title={media.isPlaying ? "Pozastavit" : "Přehrát"}
              >
                {media.isPlaying ? <Pause /> : <Play className="media-play-nudge" />}
              </button>
              <button
                type="button"
                className="media-btn"
                onClick={() => trigger("next")}
                title="Další skladba"
              >
                <SkipForward />
              </button>
            </div>
          </div>
        )}
      </div>
    </PanelShell>
  );
};
