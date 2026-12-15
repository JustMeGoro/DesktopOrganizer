import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeftRight,
  BatteryCharging,
  Calendar,
  Check,
  ClipboardList,
  Clock,
  Cpu,
  FolderKanban,
  FolderPlus,
  GraduationCap,
  Grid3X3,
  History,
  Layers,
  LayoutDashboard,
  LayoutGrid,
  Lock,
  Magnet,
  Music,
  Palette,
  Play,
  Plus,
  PlusSquare,
  RotateCcw,
  Save,
  SlidersHorizontal,
  Sparkles,
  Star,
  StickyNote,
  Timer,
  Trash2,
  Upload,
  X,
  Zap,
} from "lucide-react";
import {
  AppearanceSettings,
  AppSettingsPayload,
  BorderStyle,
  CustomFillMode,
  CustomTextMode,
  DEFAULT_APPEARANCE,
  FontScale,
  GridDensity,
  HeaderStyle,
  PanelConfig,
  PanelKind,
  ProfilesPayload,
  ThemePreset,
} from "../types";

type SettingsSection = "widgets" | "containers" | "grid" | "visual" | "profiles";

const THEME_OPTIONS: {
  id: ThemePreset;
  name: string;
  desc: string;
  preview: string;
}[] = [
  {
    id: "gray",
    name: "Průhledná šedá",
    desc: "Neutrální mléčné šedé sklo",
    preview: "linear-gradient(135deg, rgba(96,96,102,0.75), rgba(42,42,46,0.85))",
  },
  {
    id: "dark",
    name: "Tmavé sklo",
    desc: "Vysoký kontrast pro světlé tapety",
    preview: "linear-gradient(135deg, rgba(32,32,36,0.88), rgba(12,12,15,0.95))",
  },
  {
    id: "light",
    name: "Světlé sklo",
    desc: "Čistý světlý Windows 11 styl",
    preview: "linear-gradient(135deg, rgba(248,250,252,0.88), rgba(203,213,225,0.85))",
  },
  {
    id: "blue",
    name: "Chladná modrá",
    desc: "Jemný modro-šedý tón",
    preview: "linear-gradient(135deg, rgba(44,58,86,0.85), rgba(18,24,40,0.92))",
  },
];

const ACCENT_SWATCHES = [
  "#a1a1aa",
  "#38bdf8",
  "#60a5fa",
  "#a78bfa",
  "#34d399",
  "#fbbf24",
  "#f472b6",
];

const CUSTOM_COLOR_PRESETS: {
  name: string;
  mode: CustomFillMode;
  c1: string;
  c2: string;
  angle: number;
}[] = [
  { name: "Oceán", mode: "gradient", c1: "#0284c7", c2: "#1e1b4b", angle: 145 },
  { name: "Neon", mode: "gradient", c1: "#6366f1", c2: "#ec4899", angle: 135 },
  { name: "Smaragd", mode: "gradient", c1: "#059669", c2: "#0f172a", angle: 150 },
  { name: "Západ", mode: "gradient", c1: "#f97316", c2: "#7c3aed", angle: 135 },
  { name: "Půlnoc", mode: "gradient", c1: "#1e293b", c2: "#09090b", angle: 165 },
  { name: "Bordeaux", mode: "solid", c1: "#4c1d2f", c2: "#4c1d2f", angle: 145 },
  { name: "Lesní", mode: "solid", c1: "#14532d", c2: "#14532d", angle: 145 },
  { name: "Karbon", mode: "solid", c1: "#27272a", c2: "#27272a", angle: 145 },
];

function isValidHex(val: string): boolean {
  return /^#[0-9a-fA-F]{6}$/.test(val.trim());
}

function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.replace("#", "");
  if (clean.length !== 6) return `rgba(59, 130, 246, ${alpha})`;
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

const WIDGET_CATALOG: {
  kind: PanelKind;
  name: string;
  desc: string;
  icon: React.ReactNode;
}[] = [
  {
    kind: "clock-weather",
    name: "Hodiny a počasí",
    desc: "Aktuální čas, datum a živé počasí pro tvé město",
    icon: <Clock size={16} />,
  },
  {
    kind: "calendar-tasks",
    name: "Kalendář a úkoly",
    desc: "Týdenní přehled, události z Google Kalendáře a denní úkoly",
    icon: <Calendar size={16} />,
  },
  {
    kind: "system-monitor",
    name: "Stav počítače",
    desc: "Živé využití CPU, RAM, zaplnění disků a volitelně baterie",
    icon: <Cpu size={16} />,
  },
  {
    kind: "battery",
    name: "Baterie (samostatně)",
    desc: "Kompaktní widget s velkým procentem baterie a stavem nabíjení",
    icon: <BatteryCharging size={16} />,
  },
  {
    kind: "recent-items",
    name: "Poslední soubory a aplikace",
    desc: "Naposledy spuštěné položky a nedávné soubory z Windows",
    icon: <History size={16} />,
  },
  {
    kind: "media-control",
    name: "Právě hraje (Media)",
    desc: "Spotify / YouTube ovládání, přepínání skladeb a otevření zdroje",
    icon: <Music size={16} />,
  },
  {
    kind: "quick-dock",
    name: "Rychlá lišta akcí",
    desc: "1-klik na Průzkumník, Terminál, Snímek, Koš, Zamknout PC",
    icon: <Zap size={16} />,
  },
  {
    kind: "sticky-notes",
    name: "Připomínky a poznámky",
    desc: "To-Do bez termínu (připomínky) + rychlý poznámkový blok",
    icon: <StickyNote size={16} />,
  },
  {
    kind: "clipboard-history",
    name: "Historie schránky",
    desc: "Poslední zkopírované texty a odkazy s připínáním a 1-klik kopií",
    icon: <ClipboardList size={16} />,
  },
  {
    kind: "pomodoro-timer",
    name: "Časovač / Pomodoro",
    desc: "Kruhový odpočet pro soustředění (25 / 5 / 15 min nebo vlastní)",
    icon: <Timer size={16} />,
  },
  {
    kind: "school-schedule",
    name: "Školní rozvrh",
    desc: "Tvůj rozvrh Po–Pá (široký / svislý) s živým odpočtem nebo vlastní fotkou",
    icon: <GraduationCap size={16} />,
  },
  {
    kind: "favorites-dock",
    name: "Oblíbené aplikace (složky)",
    desc: "Lišta aplikací a malých 2×2 rozbalovacích složek (Office, Škola, Notion, Blender...)",
    icon: <Star size={16} />,
  },
];

export const SettingsView: React.FC = () => {
  const [section, setSection] = useState<SettingsSection>("widgets");
  const [payload, setPayload] = useState<AppSettingsPayload>({
    settings: DEFAULT_APPEARANCE,
    hideNativeIcons: false,
  });
  const [panels, setPanels] = useState<PanelConfig[]>([]);
  const [profilesData, setProfilesData] = useState<ProfilesPayload>({
    profiles: [],
    activeProfileId: null,
  });
  const [newProfileName, setNewProfileName] = useState("");
  const [hexDraft1, setHexDraft1] = useState(DEFAULT_APPEARANCE.customColor1);
  const [hexDraft2, setHexDraft2] = useState(DEFAULT_APPEARANCE.customColor2);
  const [scheduleThumb, setScheduleThumb] = useState<string | null>(null);
  const [confirmModal, setConfirmModal] = useState<{
    action: "overwrite" | "delete";
    profileId: string;
    profileName: string;
  } | null>(null);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [statusMsg, setStatusMsg] = useState<{
    type: "ok" | "err";
    text: string;
  } | null>(null);

  const previewTimerRef = useRef<number | null>(null);
  const lastPreviewTsRef = useRef<number>(0);
  const latestPreviewRef = useRef<AppearanceSettings | null>(null);

  const pushVisualPreview = (nextSettings: AppearanceSettings) => {
    latestPreviewRef.current = nextSettings;
    const fire = () => {
      const s = latestPreviewRef.current;
      if (!s) return;
      lastPreviewTsRef.current = performance.now();
      invoke("preview_appearance_cmd", { settings: s }).catch(() => {});
      try {
        localStorage.setItem("desktop-organizer-settings", JSON.stringify(s));
      } catch {
        // ignore storage errors
      }
    };

    const elapsed = performance.now() - lastPreviewTsRef.current;
    if (elapsed >= 28) {
      if (previewTimerRef.current !== null) {
        window.clearTimeout(previewTimerRef.current);
        previewTimerRef.current = null;
      }
      fire();
    } else if (previewTimerRef.current === null) {
      previewTimerRef.current = window.setTimeout(() => {
        previewTimerRef.current = null;
        fire();
      }, Math.max(8, 28 - elapsed));
    }
  };

  const refreshPanelsAndProfiles = () => {
    invoke<PanelConfig[]>("get_all_panels").then(setPanels).catch(() => {});
    invoke<ProfilesPayload>("get_profiles").then(setProfilesData).catch(() => {});
  };

  useEffect(() => {
    invoke<AppSettingsPayload>("get_app_settings")
      .then((res) => {
        const merged = { ...DEFAULT_APPEARANCE, ...res.settings };
        setPayload({
          settings: merged,
          hideNativeIcons: res.hideNativeIcons,
        });
        setHexDraft1(merged.customColor1);
        setHexDraft2(merged.customColor2);
        setDirty(false);
      })
      .catch(() => {});

    refreshPanelsAndProfiles();
    invoke<string | null>("get_schedule_image_data_url")
      .then(setScheduleThumb)
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    listen("panels-list-changed", () => refreshPanelsAndProfiles())
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    let unlistenSettings: (() => void) | undefined;
    listen<AppSettingsPayload>("settings-updated", (event) => {
      if (event.payload?.settings) {
        setPayload((prev) => ({
          ...prev,
          settings: {
            ...prev.settings,
            showBatteryInMonitor: event.payload.settings.showBatteryInMonitor,
          },
        }));
      }
    })
      .then((fn) => {
        unlistenSettings = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
      if (unlistenSettings) unlistenSettings();
      if (previewTimerRef.current !== null) {
        window.clearTimeout(previewTimerRef.current);
      }
    };
  }, []);

  const flashOk = (text: string) => {
    setStatusMsg({ type: "ok", text });
    setTimeout(() => setStatusMsg(null), 2200);
  };

  const handleSave = async (overridePayload?: AppSettingsPayload) => {
    const toSave = overridePayload ?? payload;
    setSaving(true);
    setStatusMsg(null);
    try {
      await invoke("update_app_settings", { payload: toSave });
      try {
        localStorage.setItem(
          "desktop-organizer-settings",
          JSON.stringify(toSave.settings)
        );
      } catch {
        // ignore storage errors
      }
      setDirty(false);
      flashOk("Uloženo a použito!");
    } catch (err) {
      setStatusMsg({
        type: "err",
        text: `Chyba uložení: ${String(err)}`,
      });
    } finally {
      setSaving(false);
    }
  };

  const updateSettings = (
    patch: Partial<AppearanceSettings>,
    liveVisual = false
  ) => {
    setPayload((prev) => {
      const nextSettings = { ...prev.settings, ...patch };
      if (liveVisual) {
        pushVisualPreview(nextSettings);
      }
      return {
        ...prev,
        settings: nextSettings,
      };
    });
    setDirty(true);
  };

  const updateHideNative = (hideNativeIcons: boolean) => {
    setPayload((prev) => ({ ...prev, hideNativeIcons }));
    setDirty(true);
  };

  const handleToggleWidget = async (kind: PanelKind, enabled: boolean) => {
    try {
      const updated = await invoke<PanelConfig[]>("toggle_widget_cmd", {
        kind,
        enabled,
      });
      setPanels(updated);
      flashOk(enabled ? "Widget zapnut" : "Widget skryt");
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleToggleBatteryInMonitor = async (enabled: boolean) => {
    const nextPayload: AppSettingsPayload = {
      ...payload,
      settings: {
        ...payload.settings,
        showBatteryInMonitor: enabled,
      },
    };
    setPayload(nextPayload);
    try {
      await invoke("update_app_settings", { payload: nextPayload });
      try {
        localStorage.setItem(
          "desktop-organizer-settings",
          JSON.stringify(nextPayload.settings)
        );
      } catch {
        // ignore storage errors
      }
      flashOk(
        enabled
          ? "Baterie ve Stavu počítače zobrazena"
          : "Baterie ve Stavu počítače skryta"
      );
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleCreateContainer = async (kind: PanelKind) => {
    try {
      await invoke("create_panel_cmd", { kind });
      refreshPanelsAndProfiles();
    invoke<string | null>("get_schedule_image_data_url")
      .then(setScheduleThumb)
      .catch(() => {});
      flashOk("Nový panel přidán na plochu");
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleDeletePanel = async (panelId: string) => {
    try {
      await invoke("delete_panel", { panelId });
      refreshPanelsAndProfiles();
    invoke<string | null>("get_schedule_image_data_url")
      .then(setScheduleThumb)
      .catch(() => {});
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleSaveProfile = async () => {
    const name = newProfileName.trim();
    if (!name) return;
    try {
      const next = await invoke<ProfilesPayload>("save_current_as_profile", {
        name,
      });
      setProfilesData(next);
      setNewProfileName("");
      flashOk(`Profil „${name}“ uložen`);
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleOverwriteProfile = async (profileId: string, profileName: string) => {
    try {
      const next = await invoke<ProfilesPayload>("overwrite_profile", {
        profileId,
      });
      setProfilesData(next);
      flashOk(`Aktuální rozložení uloženo do profilu „${profileName}“`);
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleApplyProfile = async (profileId: string) => {
    try {
      const next = await invoke<ProfilesPayload>("apply_profile", { profileId });
      setProfilesData(next);
      refreshPanelsAndProfiles();
    invoke<string | null>("get_schedule_image_data_url")
      .then(setScheduleThumb)
      .catch(() => {});
      // Refresh settings as well in case the profile carried its own grid dimensions
      invoke<AppSettingsPayload>("get_app_settings")
        .then((res) =>
          setPayload({
            settings: { ...DEFAULT_APPEARANCE, ...res.settings },
            hideNativeIcons: res.hideNativeIcons,
          })
        )
        .catch(() => {});
      flashOk("Profil plochy načten v uloženém rozložení");
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleDeleteProfile = async (profileId: string, profileName: string) => {
    try {
      const next = await invoke<ProfilesPayload>("delete_profile", {
        profileId,
      });
      setProfilesData(next);
      flashOk(`Profil „${profileName}“ byl smazán`);
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleUploadSchedulePhoto = async () => {
    try {
      const selected = await open({
        multiple: false,
        title: "Vyber fotku svého rozvrhu",
        filters: [
          {
            name: "Obrázky",
            extensions: ["png", "jpg", "jpeg", "webp"],
          },
        ],
      });
      if (typeof selected !== "string") return;
      const savedPath = await invoke<string>("upload_schedule_image_cmd", {
        sourcePath: selected,
      });
      setPayload((prev) => ({
        ...prev,
        settings: {
          ...prev.settings,
          scheduleImagePath: savedPath,
          scheduleDisplayMode: "image",
        },
      }));
      const imgUrl = await invoke<string | null>("get_schedule_image_data_url");
      setScheduleThumb(imgUrl);
      flashOk("Fotka rozvrhu nahrána a aktivována!");
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleClearSchedulePhoto = async () => {
    try {
      await invoke("clear_schedule_image_cmd");
      setScheduleThumb(null);
      setPayload((prev) => ({
        ...prev,
        settings: {
          ...prev.settings,
          scheduleImagePath: "",
          scheduleDisplayMode: "interactive",
        },
      }));
      flashOk("Fotka rozvrhu odebrána");
    } catch (err) {
      setStatusMsg({ type: "err", text: String(err) });
    }
  };

  const handleHeaderMouseDown = (e: React.MouseEvent) => {
    const target = e.target as HTMLElement;
    if (target.closest("button")) return;
    if (e.button === 0) {
      getCurrentWindow().startDragging().catch(() => {});
    }
  };

  const { settings } = payload;
  const containerPanels = panels.filter(
    (p) => p.kind === "icon-container" || p.kind === "folder-portal"
  );

  return (
    <div className="settings-window">
      <div className="settings-header" onMouseDown={handleHeaderMouseDown}>
        <div className="settings-header-title">
          <SlidersHorizontal size={16} />
          <span>DesktopOrganizer — Řídicí centrum</span>
          {dirty && <span className="settings-dirty-pill">Neuložené změny</span>}
        </div>
        <button
          className="icon-btn danger"
          onClick={() => getCurrentWindow().close().catch(() => {})}
          title="Zavřít nastavení"
        >
          <X size={15} />
        </button>
      </div>

      <div className="settings-shell">
        <aside className="settings-sidebar">
          <button
            className={`sidebar-nav-btn ${section === "widgets" ? "active" : ""}`}
            onClick={() => setSection("widgets")}
          >
            <LayoutGrid size={15} />
            <span>Widgety</span>
          </button>
          <button
            className={`sidebar-nav-btn ${section === "containers" ? "active" : ""}`}
            onClick={() => setSection("containers")}
          >
            <FolderKanban size={15} />
            <span>Kontejnery</span>
            <span className="sidebar-count">{containerPanels.length}</span>
          </button>
          <button
            className={`sidebar-nav-btn ${section === "grid" ? "active" : ""}`}
            onClick={() => setSection("grid")}
          >
            <Grid3X3 size={15} />
            <span>Mřížka plochy</span>
          </button>
          <button
            className={`sidebar-nav-btn ${section === "visual" ? "active" : ""}`}
            onClick={() => setSection("visual")}
          >
            <Palette size={15} />
            <span>Vizuál a styl</span>
          </button>
          <button
            className={`sidebar-nav-btn ${section === "profiles" ? "active" : ""}`}
            onClick={() => setSection("profiles")}
          >
            <Layers size={15} />
            <span>Profily a plocha</span>
          </button>

          <div style={{ flex: 1 }} />

          <button
            className="sidebar-quick-btn"
            onClick={() => invoke("auto_arrange_windows").catch(() => {})}
          >
            <LayoutDashboard size={14} />
            Seřadit okna na monitor
          </button>
        </aside>

        <main className="settings-body">
          {section === "widgets" && (
            <>
              <div className="settings-heading">
                <h2>Widgety na ploše</h2>
                <p>
                  Jedním přepínačem zapneš nebo vypneš jakýkoli widget. Pak klikni na
                  „Seřadit okna na monitor“, aby vše pěkně zapadlo.
                </p>
              </div>
              <div className="widget-catalog-grid">
                {WIDGET_CATALOG.map((w) => {
                  const isActive = panels.some((p) => p.kind === w.kind);
                  return (
                    <div
                      key={w.kind}
                      className={`widget-catalog-card ${isActive ? "active" : ""}`}
                    >
                      <div className="widget-catalog-top">
                        <div className="widget-catalog-icon">{w.icon}</div>
                        <label className="switch">
                          <input
                            type="checkbox"
                            checked={isActive}
                            onChange={(e) =>
                              handleToggleWidget(w.kind, e.target.checked)
                            }
                          />
                          <span className="switch-slider" />
                        </label>
                      </div>
                      <div className="widget-catalog-name">{w.name}</div>
                      <div className="widget-catalog-desc">{w.desc}</div>
                      {w.kind === "system-monitor" && (
                        <div className="widget-card-subtoggle">
                          <span className="widget-card-subtoggle-label">
                            <BatteryCharging size={12} />
                            Zobrazit baterii uvnitř
                          </span>
                          <label className="switch switch-sm">
                            <input
                              type="checkbox"
                              checked={settings.showBatteryInMonitor}
                              onChange={(e) =>
                                handleToggleBatteryInMonitor(e.target.checked)
                              }
                            />
                            <span className="switch-slider" />
                          </label>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </>
          )}

          {section === "containers" && (
            <>
              <div className="settings-heading">
                <h2>Kontejnery a živé složky</h2>
                <p>
                  Spravuj kontejnery na ikony i živé portály složek (např. Stažené soubory).
                </p>
              </div>

              <div className="settings-btn-row">
                <button
                  className="settings-action-btn"
                  onClick={() => handleCreateContainer("icon-container")}
                >
                  <PlusSquare size={15} /> Nový kontejner na ikony
                </button>
                <button
                  className="settings-action-btn"
                  onClick={() => handleCreateContainer("folder-portal")}
                >
                  <FolderPlus size={15} /> Nová živá složka (Portal)
                </button>
                <button
                  className="settings-action-btn secondary"
                  onClick={() => invoke("auto_organize_desktop_cmd").catch(() => {})}
                >
                  <Sparkles size={15} /> Roztřídit ikony plochy
                </button>
              </div>

              <div className="panel-manage-list">
                {containerPanels.length === 0 ? (
                  <div className="settings-section" style={{ opacity: 0.7 }}>
                    Zatím nemáš žádné kontejnery. Přidej si první tlačítkem výše.
                  </div>
                ) : (
                  containerPanels.map((p) => (
                    <div key={p.id} className="panel-manage-row">
                      <div>
                        <div className="settings-label">{p.title}</div>
                        <div className="settings-sub">
                          {p.kind === "folder-portal"
                            ? `Živá složka: ${p.folderPath || "nevybráno"}`
                            : `Kontejner na ikony (${p.items.length} položek)`}
                        </div>
                      </div>
                      <button
                        className="icon-btn danger"
                        onClick={() => handleDeletePanel(p.id)}
                        title="Odstranit kontejner"
                      >
                        <Trash2 size={14} />
                      </button>
                    </div>
                  ))
                )}
              </div>
            </>
          )}

          {section === "grid" && (
            <>
              <div className="settings-heading">
                <h2>Mřížka plochy (jako na mobilu)</h2>
                <p>
                  Widgety a kontejnery se po přesunutí nebo změně velikosti automaticky přichytí do přesných buněk mřížky. Po změně klikni na <b>Uložit a použít</b>.
                </p>
              </div>

              <div className="settings-section">
                <label className="toggle-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label" style={{ display: "flex", alignItems: "center", gap: 6 }}>
                      <Magnet size={14} color="#38bdf8" /> Přichytávat widgety k pevné mřížce
                    </div>
                    <div className="settings-sub">
                      Pustíš okno po přesunu nebo změně velikosti → plynule zapadne do nejbližších buněk
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={settings.gridSnapEnabled}
                    onChange={(e) =>
                      updateSettings({ gridSnapEnabled: e.target.checked })
                    }
                  />
                </label>

                <label className="toggle-row">
                  <div>
                    <div className="settings-label">Zobrazit vodicí mřížku na ploše</div>
                    <div className="settings-sub">
                      Vykreslí na ploše jemné buňky mřížky (průhledné, kliká se normálně skrz ně)
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={settings.showGridOverlay}
                    onChange={(e) =>
                      updateSettings({ showGridOverlay: e.target.checked })
                    }
                  />
                </label>
              </div>

              <div className="settings-section">
                <div className="settings-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label">Počet sloupců (šířka)</div>
                    <div className="settings-sub">Více sloupců = jemnější dělení plochy</div>
                  </div>
                  <div className="segmented-control">
                    {[4, 6, 8, 10, 12].map((c) => (
                      <button
                        key={c}
                        className={`seg-btn ${settings.gridColumns === c ? "active" : ""}`}
                        onClick={() => updateSettings({ gridColumns: c })}
                      >
                        {c}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="settings-row">
                  <div>
                    <div className="settings-label">Počet řádků (výška)</div>
                    <div className="settings-sub">Kolik řádků buněk bude na výšku obrazovky</div>
                  </div>
                  <div className="segmented-control">
                    {[3, 4, 5, 6, 8].map((r) => (
                      <button
                        key={r}
                        className={`seg-btn ${settings.gridRows === r ? "active" : ""}`}
                        onClick={() => updateSettings({ gridRows: r })}
                      >
                        {r}
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              <div className="settings-two-col">
                <div className="settings-section">
                  <div className="settings-row">
                    <div>
                      <div className="settings-label">Mezera mezi buňkami</div>
                      <div className="settings-sub">Rozestup mezi widgety</div>
                    </div>
                    <span className="settings-value">{settings.gridGap} px</span>
                  </div>
                  <input
                    type="range"
                    min={4}
                    max={28}
                    step={2}
                    value={settings.gridGap}
                    onChange={(e) =>
                      updateSettings({ gridGap: Number(e.target.value) })
                    }
                    className="settings-slider"
                  />
                </div>

                <div className="settings-section">
                  <div className="settings-row">
                    <div>
                      <div className="settings-label">Okraj od krajů monitoru</div>
                      <div className="settings-sub">Odsazení celé mřížky od hrany</div>
                    </div>
                    <span className="settings-value">{settings.gridMargin} px</span>
                  </div>
                  <input
                    type="range"
                    min={6}
                    max={40}
                    step={2}
                    value={settings.gridMargin}
                    onChange={(e) =>
                      updateSettings({ gridMargin: Number(e.target.value) })
                    }
                    className="settings-slider"
                  />
                </div>
              </div>

              <div className="settings-section">
                <div className="settings-label" style={{ marginBottom: 8 }}>
                  Náhled rozdělení plochy ({settings.gridColumns} × {settings.gridRows} buněk)
                </div>
                <div
                  className="grid-mini-preview"
                  style={{
                    gridTemplateColumns: `repeat(${settings.gridColumns}, 1fr)`,
                    gridTemplateRows: `repeat(${settings.gridRows}, 1fr)`,
                    gap: `${Math.max(3, Math.round(settings.gridGap / 3))}px`,
                    padding: `${Math.max(5, Math.round(settings.gridMargin / 2.5))}px`,
                  }}
                >
                  {Array.from(
                    { length: settings.gridColumns * settings.gridRows },
                    (_, i) => (
                      <div key={i} className="grid-mini-cell" />
                    )
                  )}
                </div>
              </div>

              <div className="settings-btn-row">
                <button
                  className="settings-action-btn"
                  onClick={() => invoke("snap_all_to_grid_cmd").catch(() => {})}
                >
                  <Magnet size={15} /> Přichytit okna na nejbližší buňky
                </button>
                <button
                  className="settings-action-btn secondary"
                  onClick={() => invoke("auto_arrange_windows").catch(() => {})}
                >
                  <LayoutDashboard size={15} /> Automaticky poskládat vše do mřížky
                </button>
              </div>
            </>
          )}

          {section === "visual" && (
            <>
              <div className="settings-heading">
                <h2>Vizuál a styl skla</h2>
                <p>
                  Změny průhlednosti a motivu se plynule promítají <b>hned při pohybu posuvníkem</b>. Dole pak můžeš vše trvale potvrdit tlačítkem <b>Uložit a použít</b>.
                </p>
              </div>

              <div className="settings-section">
                <div className="settings-label">Barevný motiv</div>
                <div className="theme-grid">
                  {THEME_OPTIONS.map((t) => (
                    <button
                      key={t.id}
                      className={`theme-card ${settings.theme === t.id ? "active" : ""}`}
                      onClick={() => updateSettings({ theme: t.id }, true)}
                    >
                      <span
                        className="theme-swatch"
                        style={{ background: t.preview }}
                      />
                      <div className="theme-info">
                        <div className="theme-name">{t.name}</div>
                        <div className="theme-desc">{t.desc}</div>
                      </div>
                    </button>
                  ))}

                  <button
                    className={`theme-card custom-card ${
                      settings.theme === "custom" ? "active" : ""
                    }`}
                    onClick={() => updateSettings({ theme: "custom" }, true)}
                  >
                    <span
                      className="theme-swatch"
                      style={{
                        background:
                          settings.customFillMode === "solid"
                            ? settings.customColor1
                            : `linear-gradient(${settings.customGradientAngle}deg, ${settings.customColor1}, ${settings.customColor2})`,
                      }}
                    />
                    <div className="theme-info">
                      <div className="theme-name">Vlastní barva / přechod (Solid & Gradient)</div>
                      <div className="theme-desc">
                        Namíchej si libovolnou jednu barvu nebo plynulý barevný přechod
                      </div>
                    </div>
                  </button>
                </div>
              </div>

              {settings.theme === "custom" && (
                <div className="settings-section custom-color-studio">
                  <div className="settings-row">
                    <div>
                      <div className="settings-label">Typ vlastní výplně</div>
                      <div className="settings-sub">
                        Jedna čistá barva (Solid) nebo dvoubarevný přechod (Gradient)
                      </div>
                    </div>
                    <div className="segmented-control">
                      {(
                        [
                          { label: "Jedna barva (Solid)", value: "solid" },
                          { label: "Přechod (Gradient)", value: "gradient" },
                        ] as { label: string; value: CustomFillMode }[]
                      ).map((opt) => (
                        <button
                          key={opt.value}
                          className={`seg-btn ${
                            settings.customFillMode === opt.value ? "active" : ""
                          }`}
                          onClick={() =>
                            updateSettings(
                              { theme: "custom", customFillMode: opt.value },
                              true
                            )
                          }
                        >
                          {opt.label}
                        </button>
                      ))}
                    </div>
                  </div>

                  {/* Live fill + current transparency preview */}
                  {(() => {
                    const fill = Math.max(0, Math.min(1, settings.opacity));
                    const alpha =
                      fill <= 0 ? 0 : fill >= 1 ? 1 : Number(Math.pow(fill, 2.15).toFixed(3));
                    const previewBg =
                      settings.customFillMode === "solid"
                        ? hexToRgba(settings.customColor1, alpha)
                        : `linear-gradient(${settings.customGradientAngle}deg, ${hexToRgba(
                            settings.customColor1,
                            alpha
                          )} 0%, ${hexToRgba(settings.customColor2, alpha)} 100%)`;
                    return (
                      <div className="custom-preview-bar">
                        <div
                          className="custom-preview-fill"
                          style={{ background: previewBg }}
                        >
                          <span>
                            {settings.customFillMode === "solid"
                              ? `Solid • ${settings.customColor1.toUpperCase()}`
                              : `Gradient ${settings.customGradientAngle}° • ${settings.customColor1.toUpperCase()} → ${settings.customColor2.toUpperCase()}`}
                          </span>
                          <span>
                            Průhlednost {Math.round((1 - fill) * 100)} %
                          </span>
                        </div>
                      </div>
                    );
                  })()}

                  <div className="color-pickers-row">
                    <div className="color-picker-field">
                      <span className="color-picker-caption">
                        {settings.customFillMode === "solid"
                          ? "Barva pozadí"
                          : "Barva 1 (začátek)"}
                      </span>
                      <div className="color-input-box">
                        <input
                          type="color"
                          className="native-color-input"
                          value={
                            isValidHex(settings.customColor1)
                              ? settings.customColor1
                              : "#3b82f6"
                          }
                          onChange={(e) => {
                            const val = e.target.value;
                            setHexDraft1(val);
                            updateSettings(
                              { theme: "custom", customColor1: val },
                              true
                            );
                          }}
                        />
                        <input
                          type="text"
                          className="hex-text-input"
                          value={hexDraft1}
                          maxLength={7}
                          onChange={(e) => {
                            const raw = e.target.value;
                            setHexDraft1(raw);
                            const normalized = raw.startsWith("#") ? raw : `#${raw}`;
                            if (isValidHex(normalized)) {
                              updateSettings(
                                { theme: "custom", customColor1: normalized },
                                true
                              );
                            }
                          }}
                          onBlur={() => setHexDraft1(settings.customColor1)}
                        />
                      </div>
                    </div>

                    {settings.customFillMode === "gradient" && (
                      <>
                        <button
                          type="button"
                          className="swap-colors-btn"
                          title="Prohodit barvy přechodu"
                          onClick={() => {
                            const next1 = settings.customColor2;
                            const next2 = settings.customColor1;
                            setHexDraft1(next1);
                            setHexDraft2(next2);
                            updateSettings(
                              {
                                theme: "custom",
                                customColor1: next1,
                                customColor2: next2,
                              },
                              true
                            );
                          }}
                        >
                          <ArrowLeftRight size={14} />
                        </button>

                        <div className="color-picker-field">
                          <span className="color-picker-caption">
                            Barva 2 (konec)
                          </span>
                          <div className="color-input-box">
                            <input
                              type="color"
                              className="native-color-input"
                              value={
                                isValidHex(settings.customColor2)
                                  ? settings.customColor2
                                  : "#8b5cf6"
                              }
                              onChange={(e) => {
                                const val = e.target.value;
                                setHexDraft2(val);
                                updateSettings(
                                  { theme: "custom", customColor2: val },
                                  true
                                );
                              }}
                            />
                            <input
                              type="text"
                              className="hex-text-input"
                              value={hexDraft2}
                              maxLength={7}
                              onChange={(e) => {
                                const raw = e.target.value;
                                setHexDraft2(raw);
                                const normalized = raw.startsWith("#")
                                  ? raw
                                  : `#${raw}`;
                                if (isValidHex(normalized)) {
                                  updateSettings(
                                    { theme: "custom", customColor2: normalized },
                                    true
                                  );
                                }
                              }}
                              onBlur={() => setHexDraft2(settings.customColor2)}
                            />
                          </div>
                        </div>
                      </>
                    )}
                  </div>

                  {settings.customFillMode === "gradient" && (
                    <div>
                      <div className="settings-row">
                        <div className="settings-sub" style={{ marginTop: 0 }}>
                          Směr přechodu (úhel)
                        </div>
                        <span className="settings-value">
                          {settings.customGradientAngle}°
                        </span>
                      </div>
                      <input
                        type="range"
                        min={0}
                        max={360}
                        step={5}
                        value={settings.customGradientAngle}
                        onChange={(e) =>
                          updateSettings(
                            {
                              theme: "custom",
                              customGradientAngle: Number(e.target.value),
                            },
                            true
                          )
                        }
                        className="settings-slider"
                      />
                      <div className="transparency-presets">
                        {[
                          { label: "→ 90°", angle: 90 },
                          { label: "↘ 135°", angle: 135 },
                          { label: "↓ 180°", angle: 180 },
                          { label: "↗ 45°", angle: 45 },
                        ].map((dir) => (
                          <button
                            key={dir.angle}
                            type="button"
                            className={`transparency-chip ${
                              settings.customGradientAngle === dir.angle
                                ? "active"
                                : ""
                            }`}
                            onClick={() =>
                              updateSettings(
                                {
                                  theme: "custom",
                                  customGradientAngle: dir.angle,
                                },
                                true
                              )
                            }
                          >
                            {dir.label}
                          </button>
                        ))}
                      </div>
                    </div>
                  )}

                  <div>
                    <div className="settings-sub" style={{ marginBottom: 6 }}>
                      Rychlé inspirace (1 klik)
                    </div>
                    <div className="gradient-presets-row">
                      {CUSTOM_COLOR_PRESETS.map((p) => (
                        <button
                          key={p.name}
                          type="button"
                          className="gradient-preset-btn"
                          onClick={() => {
                            setHexDraft1(p.c1);
                            setHexDraft2(p.c2);
                            updateSettings(
                              {
                                theme: "custom",
                                customFillMode: p.mode,
                                customColor1: p.c1,
                                customColor2: p.c2,
                                customGradientAngle: p.angle,
                              },
                              true
                            );
                          }}
                        >
                          <span
                            className="gradient-preset-dot"
                            style={{
                              background:
                                p.mode === "solid"
                                  ? p.c1
                                  : `linear-gradient(${p.angle}deg, ${p.c1}, ${p.c2})`,
                            }}
                          />
                          {p.name}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="settings-row">
                    <div>
                      <div className="settings-label">Barva textu na pozadí</div>
                      <div className="settings-sub">
                        Automaticky vybere čitelný text podle jasu tvých barev
                      </div>
                    </div>
                    <div className="segmented-control">
                      {(
                        [
                          { label: "Automaticky", value: "auto" },
                          { label: "Světlý", value: "light" },
                          { label: "Tmavý", value: "dark" },
                        ] as { label: string; value: CustomTextMode }[]
                      ).map((opt) => (
                        <button
                          key={opt.value}
                          className={`seg-btn ${
                            settings.customTextMode === opt.value ? "active" : ""
                          }`}
                          onClick={() =>
                            updateSettings(
                              { theme: "custom", customTextMode: opt.value },
                              true
                            )
                          }
                        >
                          {opt.label}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              )}

              <div className="settings-two-col">
                <div className="settings-section">
                  <div className="settings-row">
                    <div>
                      <div className="settings-label">Průhlednost pozadí</div>
                      <div className="settings-sub">
                        0 % = plná výplň motivu • 40 % = jemná barva • 100 % = úplně čiré
                      </div>
                    </div>
                    <span className="settings-value">
                      {Math.round(
                        (1 - Math.max(0, Math.min(1, settings.opacity))) * 100
                      )}{" "}
                      %
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={Math.round(
                      (1 - Math.max(0, Math.min(1, settings.opacity))) * 100
                    )}
                    onChange={(e) => {
                      const transparencyPct = Number(e.target.value);
                      updateSettings(
                        {
                          opacity: Number(
                            ((100 - transparencyPct) / 100).toFixed(3)
                          ),
                          blurEnabled: false,
                        },
                        true
                      );
                    }}
                    className="settings-slider"
                  />
                  <div className="transparency-presets">
                    {[
                      { label: "0 % Plná", pct: 0 },
                      { label: "40 % Jemná", pct: 40 },
                      { label: "70 % Lehká", pct: 70 },
                      { label: "100 % Čirá", pct: 100 },
                    ].map((preset) => {
                      const currentPct = Math.round(
                        (1 - Math.max(0, Math.min(1, settings.opacity))) * 100
                      );
                      return (
                        <button
                          key={preset.pct}
                          type="button"
                          className={`transparency-chip ${
                            currentPct === preset.pct ? "active" : ""
                          }`}
                          onClick={() =>
                            updateSettings(
                              {
                                opacity: Number(
                                  ((100 - preset.pct) / 100).toFixed(3)
                                ),
                                blurEnabled: false,
                              },
                              true
                            )
                          }
                        >
                          {preset.label}
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="settings-section">
                  <div className="settings-row">
                    <div>
                      <div className="settings-label">Zaoblení rohů</div>
                      <div className="settings-sub">Plynulé zaoblení všech panelů (4–22 px)</div>
                    </div>
                    <span className="settings-value">{settings.cornerRadius} px</span>
                  </div>
                  <input
                    type="range"
                    min={4}
                    max={22}
                    value={settings.cornerRadius}
                    onChange={(e) =>
                      updateSettings(
                        { cornerRadius: Number(e.target.value) },
                        true
                      )
                    }
                    className="settings-slider"
                  />
                </div>
              </div>

              <div className="settings-section">
                <div className="settings-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label">Velikost ikon</div>
                    <div className="settings-sub">V kontejnerech a mřížkách</div>
                  </div>
                  <div className="segmented-control">
                    {[
                      { label: "Malé", value: 28 },
                      { label: "Střední", value: 36 },
                      { label: "Velké", value: 46 },
                    ].map((opt) => (
                      <button
                        key={opt.value}
                        className={`seg-btn ${settings.iconSize === opt.value ? "active" : ""}`}
                        onClick={() =>
                          updateSettings({ iconSize: opt.value }, true)
                        }
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="settings-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label">Síla rámečku</div>
                    <div className="settings-sub">Kontrast 1px okraje kolem panelů</div>
                  </div>
                  <div className="segmented-control">
                    {(
                      [
                        { label: "Jemný", value: "subtle" },
                        { label: "Normální", value: "normal" },
                        { label: "Výrazný", value: "strong" },
                      ] as { label: string; value: BorderStyle }[]
                    ).map((opt) => (
                      <button
                        key={opt.value}
                        className={`seg-btn ${settings.borderStyle === opt.value ? "active" : ""}`}
                        onClick={() =>
                          updateSettings({ borderStyle: opt.value }, true)
                        }
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="settings-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label">Velikost písma</div>
                    <div className="settings-sub">Popisky ikon a texty ve widgetech</div>
                  </div>
                  <div className="segmented-control">
                    {(
                      [
                        { label: "Malé", value: "small" },
                        { label: "Střední", value: "normal" },
                        { label: "Velké", value: "large" },
                      ] as { label: string; value: FontScale }[]
                    ).map((opt) => (
                      <button
                        key={opt.value}
                        className={`seg-btn ${settings.fontScale === opt.value ? "active" : ""}`}
                        onClick={() =>
                          updateSettings({ fontScale: opt.value }, true)
                        }
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="settings-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label">Hustota mřížky ikon</div>
                    <div className="settings-sub">Rozestupy mezi ikonami</div>
                  </div>
                  <div className="segmented-control">
                    {(
                      [
                        { label: "Kompaktní", value: "compact" },
                        { label: "Normální", value: "normal" },
                        { label: "Vzdušná", value: "spacious" },
                      ] as { label: string; value: GridDensity }[]
                    ).map((opt) => (
                      <button
                        key={opt.value}
                        className={`seg-btn ${settings.gridDensity === opt.value ? "active" : ""}`}
                        onClick={() =>
                          updateSettings({ gridDensity: opt.value }, true)
                        }
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="settings-row">
                  <div>
                    <div className="settings-label">Styl hlavičky</div>
                    <div className="settings-sub">Klasická oddělená nebo čistě minimalistická</div>
                  </div>
                  <div className="segmented-control">
                    {(
                      [
                        { label: "Klasická", value: "classic" },
                        { label: "Minimalistická", value: "minimal" },
                      ] as { label: string; value: HeaderStyle }[]
                    ).map((opt) => (
                      <button
                        key={opt.value}
                        className={`seg-btn ${settings.headerStyle === opt.value ? "active" : ""}`}
                        onClick={() =>
                          updateSettings({ headerStyle: opt.value }, true)
                        }
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              <div className="settings-section">
                <div className="settings-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label">Akcentní barva</div>
                    <div className="settings-sub">Tečka u názvu a zvýraznění prvků</div>
                  </div>
                  <div className="swatch-row">
                    {ACCENT_SWATCHES.map((color) => (
                      <button
                        key={color}
                        className={`color-swatch ${settings.accentColor === color ? "active" : ""}`}
                        style={{ backgroundColor: color }}
                        onClick={() =>
                          updateSettings({ accentColor: color }, true)
                        }
                        title={color}
                      />
                    ))}
                    <label
                      className="accent-custom-picker"
                      title="Vlastní akcentní barva"
                      style={{
                        backgroundColor: !ACCENT_SWATCHES.includes(
                          settings.accentColor
                        )
                          ? settings.accentColor
                          : "transparent",
                      }}
                    >
                      <Plus size={12} color="#fff" />
                      <input
                        type="color"
                        value={
                          isValidHex(settings.accentColor)
                            ? settings.accentColor
                            : "#38bdf8"
                        }
                        onChange={(e) =>
                          updateSettings({ accentColor: e.target.value }, true)
                        }
                      />
                    </label>
                  </div>
                </div>

                <label className="toggle-row" style={{ marginBottom: 10 }}>
                  <div>
                    <div className="settings-label">Zobrazit tečku u názvu kontejneru</div>
                    <div className="settings-sub">Malá barevná tečka v hlavičce panelu</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={settings.showAccentDot}
                    onChange={(e) =>
                      updateSettings({ showAccentDot: e.target.checked }, true)
                    }
                  />
                </label>

                <label className="toggle-row">
                  <div>
                    <div className="settings-label">Zobrazit baterii uvnitř „Stavu počítače“</div>
                    <div className="settings-sub">
                      Můžeš ji mít jak uvnitř monitoru PC, tak jako samostatný widget Baterie
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={settings.showBatteryInMonitor}
                    onChange={(e) =>
                      updateSettings(
                        { showBatteryInMonitor: e.target.checked },
                        true
                      )
                    }
                  />
                </label>
              </div>
            </>
          )}

          {section === "profiles" && (
            <>
              <div className="settings-heading">
                <h2>Profily plochy a integrace</h2>
                <p>
                  Přepínej mezi rozloženími (např. <b>Výchozí</b>, <b>Škola</b>, <b>Hraní</b>) na jedno kliknutí.
                </p>
              </div>

              <div className="settings-section">
                <div className="settings-label" style={{ marginBottom: 8 }}>
                  Uložené profily rozložení
                </div>
                <div className="profile-list">
                  {profilesData.profiles.map((prof) => {
                    const active = profilesData.activeProfileId === prof.id;
                    return (
                      <div
                        key={prof.id}
                        className={`profile-row ${active ? "active" : ""}`}
                      >
                        <div>
                          <div className="settings-label">
                            {prof.name}{" "}
                            {active && <span className="profile-active-tag">Aktivní</span>}
                          </div>
                          <div className="settings-sub">
                            {prof.panels.length} oken
                            {prof.gridColumns && prof.gridRows
                              ? ` • mřížka ${prof.gridColumns}×${prof.gridRows}`
                              : ""}
                          </div>
                        </div>
                        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                          <button
                            className="profile-load-btn"
                            onClick={() => handleApplyProfile(prof.id)}
                            title="Načíst přesné rozložení uložené v tomto profilu"
                          >
                            <Play size={11} /> Načíst
                          </button>
                          <button
                            className="profile-overwrite-btn"
                            onClick={() =>
                              setConfirmModal({
                                action: "overwrite",
                                profileId: prof.id,
                                profileName: prof.name,
                              })
                            }
                            title="Přepsat tento profil aktuálním rozložením oken na ploše"
                          >
                            <Save size={12} /> Uložit do profilu
                          </button>
                          {profilesData.profiles.length > 1 && (
                            <button
                              className="icon-btn danger"
                              onClick={() =>
                                setConfirmModal({
                                  action: "delete",
                                  profileId: prof.id,
                                  profileName: prof.name,
                                })
                              }
                              title="Smazat profil"
                            >
                              <Trash2 size={13} />
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>

                <div className="task-add-row" style={{ marginTop: 10 }}>
                  <input
                    className="task-input"
                    placeholder="Uložit aktuální plochu jako nový profil (např. Hraní)..."
                    value={newProfileName}
                    onChange={(e) => setNewProfileName(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleSaveProfile();
                    }}
                  />
                  <button
                    className="settings-action-btn"
                    onClick={handleSaveProfile}
                    style={{ padding: "6px 12px" }}
                  >
                    <Plus size={14} /> Uložit profil
                  </button>
                </div>
              </div>

              <div className="settings-section">
                <label className="toggle-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label" style={{ display: "flex", alignItems: "center", gap: 6 }}>
                      <Lock size={13} /> Zamknout rozložení oken
                    </div>
                    <div className="settings-sub">
                      Zabrání nechtěnému posunutí nebo změně velikosti kontejnerů
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={settings.lockLayout}
                    onChange={(e) =>
                      updateSettings({ lockLayout: e.target.checked })
                    }
                  />
                </label>

                <label className="toggle-row" style={{ marginBottom: 12 }}>
                  <div>
                    <div className="settings-label">Skrýt nativní ikony plochy Windows</div>
                    <div className="settings-sub">
                      Na ploše zůstanou vidět jen tvé čisté kontejnery
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={payload.hideNativeIcons}
                    onChange={(e) => updateHideNative(e.target.checked)}
                  />
                </label>

                <label className="toggle-row">
                  <div>
                    <div className="settings-label">Spouštět automaticky po startu Windows</div>
                    <div className="settings-sub">
                      Spustí DesktopOrganizer automaticky na pozadí po přihlášení
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={settings.startWithWindows}
                    onChange={(e) =>
                      updateSettings({ startWithWindows: e.target.checked })
                    }
                  />
                </label>
              </div>

              <div className="settings-section">
                <div className="settings-row">
                  <div>
                    <div className="settings-label">Rezerva pro vysouvací lištu</div>
                    <div className="settings-sub">
                      Kolik pixelů vynechat u kraje pro auto-hide lištu při řazení
                    </div>
                  </div>
                  <span className="settings-value">{settings.taskbarPadding} px</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={90}
                  step={4}
                  value={settings.taskbarPadding}
                  onChange={(e) =>
                    updateSettings({ taskbarPadding: Number(e.target.value) })
                  }
                  className="settings-slider"
                />
              </div>

              <div className="settings-section">
                <div className="settings-row" style={{ marginBottom: 10 }}>
                  <div>
                    <div className="settings-label" style={{ display: "flex", alignItems: "center", gap: 6 }}>
                      <GraduationCap size={14} color="#38bdf8" /> Školní rozvrh (interaktivní / vlastní fotka)
                    </div>
                    <div className="settings-sub">
                      Můžeš používat interaktivní rozvrh s odpočtem hodin nebo si nahrát fotku vlastního rozvrhu
                    </div>
                  </div>
                  <div className="segmented-control">
                    <button
                      className={`seg-btn ${settings.scheduleDisplayMode === "interactive" ? "active" : ""}`}
                      onClick={() =>
                        updateSettings({ scheduleDisplayMode: "interactive" })
                      }
                    >
                      Interaktivní
                    </button>
                    <button
                      className={`seg-btn ${settings.scheduleDisplayMode === "image" ? "active" : ""}`}
                      onClick={() =>
                        updateSettings({ scheduleDisplayMode: "image" })
                      }
                    >
                      Fotka
                    </button>
                  </div>
                </div>

                <div className="settings-btn-row">
                  <button
                    className="settings-action-btn"
                    onClick={handleUploadSchedulePhoto}
                  >
                    <Upload size={14} /> Nahrát fotku rozvrhu...
                  </button>
                  {scheduleThumb && (
                    <button
                      className="settings-action-btn secondary"
                      onClick={handleClearSchedulePhoto}
                    >
                      <Trash2 size={14} /> Odebrat fotku
                    </button>
                  )}
                </div>

                {scheduleThumb && (
                  <div className="schedule-thumb-box">
                    <img
                      src={scheduleThumb}
                      alt="Náhled rozvrhu"
                      className="schedule-thumb-img"
                    />
                  </div>
                )}
              </div>

              <div className="settings-section">
                <div className="settings-label">Google Kalendář (iCal URL)</div>
                <div className="settings-sub" style={{ marginBottom: 8 }}>
                  Google Kalendář → <b>Nastavení kalendáře → Integrovat kalendář → Tajná adresa ve formátu iCal</b> (víc kalendářů dej na nové řádky).
                </div>
                <textarea
                  className="settings-textarea"
                  rows={2}
                  placeholder="https://calendar.google.com/calendar/ical/.../basic.ics"
                  value={settings.googleCalendarIcsUrl || ""}
                  onChange={(e) =>
                    updateSettings({ googleCalendarIcsUrl: e.target.value })
                  }
                />
              </div>

              <div className="settings-section">
                <button
                  className="settings-action-btn secondary"
                  onClick={() => {
                    const resetPayload: AppSettingsPayload = {
                      ...payload,
                      settings: { ...DEFAULT_APPEARANCE },
                    };
                    setPayload(resetPayload);
                    handleSave(resetPayload);
                  }}
                >
                  <RotateCcw size={15} /> Obnovit výchozí vzhled
                </button>
              </div>
            </>
          )}
        </main>
      </div>

      <div className="settings-footer">
        <div className="settings-footer-status">
          {statusMsg?.type === "err" ? (
            <span style={{ color: "#fca5a5" }}>{statusMsg.text}</span>
          ) : statusMsg?.type === "ok" ? (
            <span
              style={{
                color: "#6ee7b7",
                display: "flex",
                alignItems: "center",
                gap: 5,
              }}
            >
              <Check size={14} /> {statusMsg.text}
            </span>
          ) : dirty ? (
            <span>Klikni na Uložit pro projevení změn</span>
          ) : (
            <span>Všechny změny jsou uložené</span>
          )}
        </div>
        <button
          className="settings-save-btn"
          disabled={saving}
          onClick={() => handleSave()}
        >
          <Save size={14} />
          {saving ? "Ukládám..." : "Uložit a použít"}
        </button>
      </div>

      {confirmModal && (
        <div
          className="confirm-backdrop"
          onClick={() => setConfirmModal(null)}
        >
          <div className="confirm-dialog" onClick={(e) => e.stopPropagation()}>
            <div className="confirm-title">
              {confirmModal.action === "overwrite"
                ? `Přepsat profil „${confirmModal.profileName}“?`
                : `Smazat profil „${confirmModal.profileName}“?`}
            </div>
            <div className="confirm-desc">
              {confirmModal.action === "overwrite"
                ? `Do profilu „${confirmModal.profileName}“ se uloží aktuální rozložení všech ${panels.length} oken na ploše (přesné pozice, velikosti, režimy zobrazení i nastavení mřížky ${settings.gridColumns}×${settings.gridRows}). Původní uložené rozložení tohoto profilu bude přepsáno.`
                : `Profil „${confirmModal.profileName}“ bude trvale odstraněn. Tuto akci nelze vrátit zpět.`}
            </div>
            <div className="confirm-actions">
              <button
                className="settings-action-btn secondary"
                onClick={() => setConfirmModal(null)}
              >
                Zrušit
              </button>
              <button
                className={`confirm-primary-btn ${
                  confirmModal.action === "delete" ? "danger" : ""
                }`}
                onClick={() => {
                  const m = confirmModal;
                  setConfirmModal(null);
                  if (m.action === "overwrite") {
                    handleOverwriteProfile(m.profileId, m.profileName);
                  } else {
                    handleDeleteProfile(m.profileId, m.profileName);
                  }
                }}
              >
                {confirmModal.action === "overwrite"
                  ? "Ano, uložit do profilu"
                  : "Ano, smazat profil"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
