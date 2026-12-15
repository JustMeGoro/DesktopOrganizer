use crate::models::CalendarEvent;
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};

pub async fn fetch_google_calendar_events(ics_urls_raw: &str) -> Result<Vec<CalendarEvent>, String> {
    let urls: Vec<&str> = ics_urls_raw
        .lines()
        .map(str::trim)
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .collect();

    if urls.is_empty() {
        return Ok(Vec::new());
    }

    let client = reqwest::Client::new();
    let mut all_events = Vec::new();

    for url in urls {
        let resp = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("Chyba stažení kalendáře: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("Google Kalendář vrátil stav {}", resp.status()));
        }

        let text = resp
            .text()
            .await
            .map_err(|e| format!("Chyba čtení kalendáře: {}", e))?;

        all_events.extend(parse_ics(&text));
    }

    // Keep events within [-60, +180] days of today for fast rendering
    let today = Local::now().date_naive();
    let min_date = today - chrono::Duration::days(60);
    let max_date = today + chrono::Duration::days(180);

    all_events.retain(|ev| {
        NaiveDate::parse_from_str(&ev.date, "%Y-%m-%d")
            .map(|d| d >= min_date && d <= max_date)
            .unwrap_or(false)
    });

    all_events.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| b.all_day.cmp(&a.all_day))
            .then_with(|| a.time_range.cmp(&b.time_range))
    });

    Ok(all_events)
}

fn unfold_ics_lines(raw: &str) -> Vec<String> {
    let normalized = raw.replace("\r\n", "\n");
    let mut lines: Vec<String> = Vec::new();
    for line in normalized.split('\n') {
        if (line.starts_with(' ') || line.starts_with('\t')) && !lines.is_empty() {
            if let Some(last) = lines.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            lines.push(line.to_string());
        }
    }
    lines
}

fn unescape_ics_text(s: &str) -> String {
    s.replace("\\n", " ")
        .replace("\\N", " ")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

fn parse_ics_datetime(val: &str) -> Option<(String, Option<String>, bool)> {
    let v = val.trim();
    // All-day date: YYYYMMDD
    if v.len() == 8 && v.chars().all(|c| c.is_ascii_digit()) {
        let d = NaiveDate::parse_from_str(v, "%Y%m%d").ok()?;
        return Some((d.format("%Y-%m-%d").to_string(), None, true));
    }

    // UTC datetime: YYYYMMDDTHHMMSSZ
    if v.ends_with('Z') && v.len() >= 16 {
        let naive = NaiveDateTime::parse_from_str(&v[..15], "%Y%m%dT%H%M%S").ok()?;
        let utc_dt: DateTime<Utc> = Utc.from_utc_datetime(&naive);
        let local_dt = utc_dt.with_timezone(&Local);
        return Some((
            local_dt.format("%Y-%m-%d").to_string(),
            Some(local_dt.format("%H:%M").to_string()),
            false,
        ));
    }

    // Floating / TZID local datetime: YYYYMMDDTHHMMSS
    if v.len() >= 15 {
        let naive = NaiveDateTime::parse_from_str(&v[..15], "%Y%m%dT%H%M%S").ok()?;
        return Some((
            naive.format("%Y-%m-%d").to_string(),
            Some(naive.format("%H:%M").to_string()),
            false,
        ));
    }

    None
}

fn parse_ics(raw: &str) -> Vec<CalendarEvent> {
    let lines = unfold_ics_lines(raw);
    let mut events = Vec::new();
    let mut in_event = false;

    let mut uid = String::new();
    let mut summary = String::new();
    let mut location = String::new();
    let mut dtstart = String::new();
    let mut dtend = String::new();

    for line in lines {
        if line == "BEGIN:VEVENT" {
            in_event = true;
            uid.clear();
            summary.clear();
            location.clear();
            dtstart.clear();
            dtend.clear();
            continue;
        }
        if line == "END:VEVENT" {
            if in_event && !summary.is_empty() && !dtstart.is_empty() {
                if let Some((date, start_time, all_day)) = parse_ics_datetime(&dtstart) {
                    let end_time = parse_ics_datetime(&dtend).and_then(|(_, t, _)| t);
                    let time_range = if all_day {
                        "Celý den".to_string()
                    } else {
                        match (start_time, end_time) {
                            (Some(s), Some(e)) => format!("{} - {}", s, e),
                            (Some(s), None) => s,
                            _ => "Událost".to_string(),
                        }
                    };

                    events.push(CalendarEvent {
                        id: if uid.is_empty() {
                            format!("gcal-{}-{}", date, events.len())
                        } else {
                            uid.clone()
                        },
                        title: unescape_ics_text(&summary),
                        date,
                        time_range,
                        all_day,
                        location: if location.is_empty() {
                            None
                        } else {
                            Some(unescape_ics_text(&location))
                        },
                        source: "google".to_string(),
                    });
                }
            }
            in_event = false;
            continue;
        }

        if !in_event {
            continue;
        }

        if let Some((key_part, value)) = line.split_once(':') {
            let prop_name = key_part.split(';').next().unwrap_or("").to_uppercase();
            match prop_name.as_str() {
                "UID" => uid = value.trim().to_string(),
                "SUMMARY" => summary = value.trim().to_string(),
                "LOCATION" => location = value.trim().to_string(),
                "DTSTART" => dtstart = value.trim().to_string(),
                "DTEND" => dtend = value.trim().to_string(),
                _ => {}
            }
        }
    }

    events
}
