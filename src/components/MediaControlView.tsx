import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ExternalLink,
  Music,
  Pause,
  Play,
  SkipBack,
  SkipForward,
} from "lucide-react";
import { MediaInfo, PanelConfig } from "../types";
import { PanelShell } from "./PanelShell";

interface Props {
  panel: PanelConfig;
  onUpdatePanel: (next: PanelConfig) => Promise<void>;
  onDeletePanel: () => Promise<void>;
}

export const MediaControlView: React.FC<Props> = ({
  panel,
  onUpdatePanel,
  onDeletePanel,
}) => {
  const [media, setMedia] = useState<MediaInfo | null>(null);

  const load = () => {
    invoke<MediaInfo>("get_media_info").then(setMedia).catch(() => {});
  };

  useEffect(() => {
    load();
    const id = setInterval(load, 3000);
    return () => clearInterval(id);
  }, []);

  const trigger = async (action: "play_pause" | "next" | "previous") => {
    await invoke("media_action", { action }).catch(() => {});
    setTimeout(load, 250);
  };

  const openSource = () => {
    invoke("open_media_source_cmd", {
      sourceApp: media?.sourceApp || "",
    }).catch(() => {});
  };

  return (
    <PanelShell
      panel={panel}
      onUpdatePanel={onUpdatePanel}
      onDeletePanel={onDeletePanel}
      headerActions={
        media?.available ? (
          <button
            className="icon-btn"
            onClick={openSource}
            title={`Otevřít zdroj (${media.sourceLabel})`}
          >
            <ExternalLink size={12} />
          </button>
        ) : undefined
      }
    >
      <div className="panel-body" style={{ display: "flex", flexDirection: "column", justifyContent: "space-between", gap: 8 }}>
        {!media || !media.available ? (
          <div className="empty-dropzone" style={{ minHeight: 72 }}>
            <Music size={18} />
            <div>Nic právě nehraje (Spotify, YouTube...)</div>
          </div>
        ) : (
          <>
            <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0 }}>
              <div className="media-art-box">
                <Music size={20} color="#e2e8f0" />
              </div>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div className="media-title" title={media.title}>
                  {media.title || "Bez názvu"}
                </div>
                <div className="media-artist" title={media.artist}>
                  {media.artist || media.album || media.sourceLabel}
                </div>
              </div>
              <button
                className="media-source-btn"
                onClick={openSource}
                title={`Přejít do ${media.sourceLabel}`}
              >
                <ExternalLink size={11} />
                <span>{media.sourceLabel}</span>
              </button>
            </div>

            <div className="media-controls-row">
              <button
                className="media-btn"
                onClick={() => trigger("previous")}
                title="Předchozí skladba"
              >
                <SkipBack size={16} />
              </button>
              <button
                className="media-btn primary"
                onClick={() => trigger("play_pause")}
                title={media.isPlaying ? "Pozastavit" : "Přehrát"}
              >
                {media.isPlaying ? <Pause size={17} /> : <Play size={17} />}
              </button>
              <button
                className="media-btn"
                onClick={() => trigger("next")}
                title="Další skladba"
              >
                <SkipForward size={16} />
              </button>
            </div>
          </>
        )}
      </div>
    </PanelShell>
  );
};
