export type PanelKind =
  | "icon-container"
  | "folder-portal"
  | "clock-weather"
  | "calendar-tasks";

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

export interface WeatherData {
  city: string;
  temperatureC: number;
  weatherCode: number;
  description: string;
  isDay: boolean;
}
