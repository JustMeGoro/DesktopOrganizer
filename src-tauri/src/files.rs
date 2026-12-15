use crate::icons::get_icon_data_url;
use crate::models::FileEntry;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub fn desktop_directories() -> Vec<PathBuf> {
    let mut dirs_list = Vec::new();
    if let Some(user_desktop) = dirs::desktop_dir() {
        dirs_list.push(user_desktop);
    }
    let public_desktop = PathBuf::from(r"C:\Users\Public\Desktop");
    if public_desktop.exists() && !dirs_list.contains(&public_desktop) {
        dirs_list.push(public_desktop);
    }
    dirs_list
}

pub fn downloads_directory() -> PathBuf {
    dirs::download_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from(r"C:\"))
}

pub fn entry_from_path(path: &Path) -> Option<FileEntry> {
    let meta = fs::metadata(path).ok()?;
    let name = path.file_name()?.to_string_lossy().to_string();

    // Skip hidden desktop.ini / thumbs files
    let lower = name.to_lowercase();
    if lower == "desktop.ini" || lower == "thumbs.db" || name.starts_with('.') {
        return None;
    }

    let is_dir = meta.is_dir();
    let extension = if is_dir {
        String::new()
    } else {
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };

    let display_name = if extension == "lnk" || extension == "url" {
        path.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| name.clone())
    } else {
        name.clone()
    };

    let file_type = if is_dir {
        "Složka".to_string()
    } else {
        match extension.as_str() {
            "lnk" | "exe" | "msi" | "url" => "Aplikace".to_string(),
            "pdf" => "PDF".to_string(),
            "doc" | "docx" => "Word".to_string(),
            "xls" | "xlsx" | "csv" => "Tabulka".to_string(),
            "ppt" | "pptx" => "Prezentace".to_string(),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "Obrázek".to_string(),
            "mp4" | "mkv" | "avi" | "mov" => "Video".to_string(),
            "mp3" | "wav" | "flac" => "Audio".to_string(),
            "zip" | "rar" | "7z" | "tar" | "gz" => "Archiv".to_string(),
            "txt" | "md" => "Text".to_string(),
            "" => "Soubor".to_string(),
            ext => ext.to_uppercase(),
        }
    };

    let modified_ts = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let full_path = path.to_string_lossy().to_string();
    let icon_data_url = get_icon_data_url(&full_path);

    Some(FileEntry {
        name,
        display_name,
        path: full_path,
        is_dir,
        extension,
        file_type,
        size: if is_dir { 0 } else { meta.len() },
        modified_ts,
        icon_data_url,
    })
}

pub fn list_directory_entries(dir: &Path) -> Vec<FileEntry> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut entries: Vec<FileEntry> = read_dir
        .flatten()
        .filter_map(|e| entry_from_path(&e.path()))
        .collect();

    entries.sort_by(|a, b| {
        b.modified_ts
            .cmp(&a.modified_ts)
            .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
    });

    entries
}

pub fn entries_from_paths(paths: &[String]) -> Vec<FileEntry> {
    paths
        .iter()
        .filter_map(|p| entry_from_path(Path::new(p)))
        .collect()
}

pub fn list_recent_items(recent_launched: &[String], limit: usize) -> Vec<FileEntry> {
    let mut results = Vec::new();
    let mut seen_names = std::collections::HashSet::new();

    // 1. Recently launched from DesktopOrganizer (highest priority)
    for path_str in recent_launched.iter().rev() {
        if let Some(entry) = entry_from_path(Path::new(path_str)) {
            let key = entry.display_name.to_lowercase();
            if seen_names.insert(key) {
                results.push(entry);
            }
        }
    }

    // 2. Windows Recent folder (%APPDATA%\Microsoft\Windows\Recent)
    if let Some(roaming) = dirs::config_dir() {
        let recent_dir = roaming.join("Microsoft").join("Windows").join("Recent");
        if let Ok(read_dir) = fs::read_dir(&recent_dir) {
            let mut win_recent: Vec<FileEntry> = read_dir
                .flatten()
                .filter_map(|e| entry_from_path(&e.path()))
                .filter(|e| e.extension == "lnk")
                .collect();
            win_recent.sort_by(|a, b| b.modified_ts.cmp(&a.modified_ts));
            for entry in win_recent {
                let key = entry.display_name.to_lowercase();
                if seen_names.insert(key) {
                    results.push(entry);
                    if results.len() >= limit {
                        break;
                    }
                }
            }
        }
    }

    results.truncate(limit);
    results
}

fn collect_lnk_recursive(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_lnk_recursive(&p, depth - 1, out);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false)
        {
            out.push(p);
        }
    }
}

/// Scans Windows Start Menu shortcuts so users can quickly pin installed apps (Word, Excel,
/// Notion, Blender, Hrot, VS Code, etc.) into their Favorites Dock or App Folders.
pub fn discover_installed_apps() -> Vec<FileEntry> {
    let mut roots = vec![PathBuf::from(
        r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs",
    )];
    if let Some(roaming) = dirs::config_dir() {
        roots.push(
            roaming
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    let mut raw_paths = Vec::new();
    for root in roots {
        if root.exists() {
            collect_lnk_recursive(&root, 3, &mut raw_paths);
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut entries = Vec::new();
    for p in raw_paths {
        let name_lower = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if name_lower.is_empty()
            || name_lower.contains("uninstall")
            || name_lower.contains("odinstal")
            || name_lower.contains("readme")
            || name_lower.contains("help")
            || name_lower.contains("manual")
            || name_lower.contains("documentation")
        {
            continue;
        }
        if !seen.insert(name_lower) {
            continue;
        }
        if let Some(fe) = entry_from_path(&p) {
            entries.push(fe);
        }
    }

    entries.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    entries
}

pub struct CategorizedDesktop {
    pub programs: Vec<String>,
    pub folders: Vec<String>,
    pub documents: Vec<String>,
}

pub fn scan_and_categorize_desktop() -> CategorizedDesktop {
    let mut programs = Vec::new();
    let mut folders = Vec::new();
    let mut documents = Vec::new();

    for dir in desktop_directories() {
        let Ok(read_dir) = fs::read_dir(dir) else {
            continue;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            let Some(file_entry) = entry_from_path(&path) else {
                continue;
            };
            if file_entry.is_dir {
                folders.push(file_entry.path);
            } else if matches!(
                file_entry.extension.as_str(),
                "lnk" | "exe" | "url" | "appref-ms" | "bat" | "cmd"
            ) {
                programs.push(file_entry.path);
            } else {
                documents.push(file_entry.path);
            }
        }
    }

    programs.sort();
    folders.sort();
    documents.sort();

    CategorizedDesktop {
        programs,
        folders,
        documents,
    }
}
