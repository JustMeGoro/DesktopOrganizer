export type PanelKind =
  | "icon-container"
  | "folder-portal"
  | "clock-weather"
  | "calendar-tasks"
  | "system-monitor"
  | "battery"
  | "recent-items"
  | "media-control"
  | "quick-dock"
  | "sticky-notes"
  | "clipboard-history"
  | "pomodoro-timer"
  | "school-schedule"
  | "favorites-dock";

export interface PanelConfig {
  id: string;
  kind: PanelKind;
  title: string;
  x: number;
  y: number;
  width: number;
  height: number;
  collapsed: boolean;
  opacity: number;
  accentColor?: string | null;
  items: string[];
  folderPath?: string | null;
  viewMode: "list" | "grid";
  city?: string | null;
}

export interface FileEntry {
  name: string;
  displayName: string;
  path: string;
  isDir: boolean;
  extension: string;
  fileType: string;
  size: number;
  modifiedTs: number;
  iconDataUrl?: string | null;
}

export interface TaskItem {
  id: string;
  title: string;
  date: string; // YYYY-MM-DD
  timeRange: string;
  completed: boolean;
  accent: string;
}

export interface ReminderItem {
  id: string;
  text: string;
  completed: boolean;
  pinned: boolean;
}

export interface NotesStatePayload {
  reminders: ReminderItem[];
  noteText: string;
}

export interface ClipboardEntry {
  id: string;
  text: string;
  pinned: boolean;
  timestamp: number;
}

export interface AppFolderData {
  id: string;
  name: string;
  paths: string[];
}

export interface FavoritesDockData {
  pinnedApps: string[];
  folders: AppFolderData[];
}

export interface ResolvedAppFolder {
  id: string;
  name: string;
  apps: FileEntry[];
}

export interface ResolvedFavoritesDock {
  pinnedApps: FileEntry[];
  folders: ResolvedAppFolder[];
}

export interface LayoutProfile {
  id: string;
  name: string;
  panels: PanelConfig[];
  gridColumns?: number | null;
  gridRows?: number | null;
  gridGap?: number | null;
  gridMargin?: number | null;
}

export interface ProfilesPayload {
  profiles: LayoutProfile[];
  activeProfileId?: string | null;
}

export interface WeatherData {
  city: string;
  temperatureC: number;
  weatherCode: number;
  description: string;
  isDay: boolean;
}

export interface CalendarEvent {
  id: string;
  title: string;
  date: string;
  timeRange: string;
  allDay: boolean;
  location?: string | null;
  source: string;
}

export interface DiskStat {
  name: string;
  mount: string;
  usedGb: number;
  totalGb: number;
  percent: number;
}

export interface BatteryStat {
  present: boolean;
  percent: number;
  charging: boolean;
  remainingMinutes?: number | null;
}

export interface SystemStats {
  cpuPercent: number;
  ramUsedGb: number;
  ramTotalGb: number;
  ramPercent: number;
  disks: DiskStat[];
  battery: BatteryStat;
}

export interface MediaInfo {
  available: boolean;
  title: string;
  artist: string;
  album: string;
  isPlaying: boolean;
  sourceApp: string;
  sourceLabel: string;
}

export type ThemePreset = "gray" | "dark" | "light" | "blue" | "custom";
export type CustomFillMode = "solid" | "gradient";
export type CustomTextMode = "auto" | "light" | "dark";
export type BorderStyle = "subtle" | "normal" | "strong";
export type FontScale = "small" | "normal" | "large";
export type GridDensity = "compact" | "normal" | "spacious";
export type HeaderStyle = "classic" | "minimal";

export interface AppearanceSettings {
  theme: ThemePreset;
  customFillMode: CustomFillMode;
  customColor1: string;
  customColor2: string;
  customGradientAngle: number;
  customTextMode: CustomTextMode;
  opacity: number;
  cornerRadius: number;
  iconSize: number;
  accentColor: string;
  showAccentDot: boolean;
  blurEnabled: boolean;
  borderStyle: BorderStyle;
  fontScale: FontScale;
  gridDensity: GridDensity;
  headerStyle: HeaderStyle;
  showBatteryInMonitor: boolean;
  lockLayout: boolean;
  gridSnapEnabled: boolean;
  gridColumns: number;
  gridRows: number;
  gridGap: number;
  gridMargin: number;
  showGridOverlay: boolean;
  taskbarPadding: number;
  startWithWindows: boolean;
  googleCalendarIcsUrl: string;
  scheduleDisplayMode: "interactive" | "image";
  scheduleImagePath: string;
}

export interface AppSettingsPayload {
  settings: AppearanceSettings;
  hideNativeIcons: boolean;
}

export interface WorkAreaRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface CanvasStatePayload {
  panels: PanelConfig[];
  settings: AppearanceSettings;
  workArea: WorkAreaRect;
  peekMode: boolean;
}

export const DEFAULT_APPEARANCE: AppearanceSettings = {
  theme: "gray",
  customFillMode: "gradient",
  customColor1: "#3b82f6",
  customColor2: "#8b5cf6",
  customGradientAngle: 145,
  customTextMode: "auto",
  opacity: 0.6,
  cornerRadius: 12,
  iconSize: 36,
  accentColor: "#a1a1aa",
  showAccentDot: true,
  blurEnabled: false,
  borderStyle: "normal",
  fontScale: "normal",
  gridDensity: "normal",
  headerStyle: "classic",
  showBatteryInMonitor: true,
  lockLayout: false,
  gridSnapEnabled: true,
  gridColumns: 6,
  gridRows: 4,
  gridGap: 14,
  gridMargin: 16,
  showGridOverlay: false,
  taskbarPadding: 56,
  startWithWindows: false,
  googleCalendarIcsUrl: "",
  scheduleDisplayMode: "interactive",
  scheduleImagePath: "",
};
