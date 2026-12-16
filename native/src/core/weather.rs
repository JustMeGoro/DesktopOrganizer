use crate::core::http::http_get_string;
use crate::core::models::WeatherData;
use serde::Deserialize;

#[derive(Deserialize)]
struct GeoResponse {
    results: Option<Vec<GeoResult>>,
}

#[derive(Deserialize)]
struct GeoResult {
    name: String,
    latitude: f64,
    longitude: f64,
}

#[derive(Deserialize)]
struct ForecastResponse {
    current: CurrentWeather,
}

#[derive(Deserialize)]
struct CurrentWeather {
    temperature_2m: f64,
    weather_code: i32,
    is_day: i32,
}

fn url_encode_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

pub fn fetch_weather_for_city(city: &str) -> Result<WeatherData, String> {
    let trimmed = city.trim();
    let query_city = if trimmed.is_empty() { "Praha" } else { trimmed };

    let geo_url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=cs&format=json",
        url_encode_simple(query_city)
    );
    let geo_text = http_get_string(&geo_url)?;
    let geo: GeoResponse =
        serde_json::from_str(&geo_text).map_err(|e| format!("Chyba parsování lokace: {}", e))?;

    let location = geo
        .results
        .and_then(|mut r| r.drain(..).next())
        .ok_or_else(|| format!("Město '{}' nebylo nalezeno", query_city))?;

    let forecast_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day",
        location.latitude, location.longitude
    );
    let forecast_text = http_get_string(&forecast_url)?;
    let forecast: ForecastResponse = serde_json::from_str(&forecast_text)
        .map_err(|e| format!("Chyba parsování počasí: {}", e))?;

    let code = forecast.current.weather_code;
    Ok(WeatherData {
        city: location.name,
        temperature_c: forecast.current.temperature_2m,
        weather_code: code,
        description: weather_code_to_czech(code).to_string(),
        is_day: forecast.current.is_day == 1,
    })
}

pub fn weather_code_to_czech(code: i32) -> &'static str {
    match code {
        0 => "Jasno",
        1 => "Skoro jasno",
        2 => "Polojasno",
        3 => "Zataženo",
        45 | 48 => "Mlha",
        51 | 53 | 55 => "Mrholení",
        61 | 63 | 65 => "Déšť",
        71 | 73 | 75 | 77 => "Sněžení",
        80..=82 => "Přeháňky",
        95 | 96 | 99 => "Bouřka",
        _ => "Oblačno",
    }
}
