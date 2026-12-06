/**
 * The weather badge in the board header (was components/WeatherBadge.tsx):
 * the local time (every 30 s) and the weather from `/api/weather` (every
 * 30 min). With `WEATHER_LAT`/`WEATHER_LON` set on the Worker the badge is
 * plain text (`data-weather="fixed"`); otherwise it is a button that opens
 * the location picker, and the chosen place is kept in localStorage.
 */

import { UI_HEADERS, find, h, isRecord, readJson, replaceChildren } from "./dom";
import { openLocationPicker, type SavedLocation } from "./location-picker";

const LOCATION_KEY = "bookmarks-location";
const POLL_MS = 30 * 60 * 1000;
const TICK_MS = 30_000;

type Weather = { temperature: number | null; label: string | null; icon: string; city: string | null };

function formatTime(d: Date): string {
  return d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit", hour12: false });
}

function readSavedLocation(): SavedLocation | null {
  try {
    const raw = localStorage.getItem(LOCATION_KEY);
    const value: unknown = raw ? JSON.parse(raw) : null;
    if (isRecord(value) && typeof value.lat === "number" && typeof value.lon === "number") {
      return { lat: value.lat, lon: value.lon, city: typeof value.city === "string" ? value.city : "" };
    }
    return null;
  } catch {
    return null;
  }
}

function saveLocation(loc: SavedLocation): void {
  try {
    localStorage.setItem(LOCATION_KEY, JSON.stringify(loc));
  } catch {
    // Storage disabled: the place applies until the page is reloaded.
  }
}

function asWeather(value: unknown): Weather | null {
  if (!isRecord(value)) return null;
  return {
    temperature: typeof value.temperature === "number" ? value.temperature : null,
    label: typeof value.label === "string" ? value.label : null,
    icon: typeof value.icon === "string" ? value.icon : "",
    city: typeof value.city === "string" ? value.city : null,
  };
}

/** `GET /api/weather[?lat=&lon=]`; `null` on any failure. */
export async function fetchWeather(lat?: number, lon?: number): Promise<Weather | null> {
  try {
    const q = lat !== undefined && lon !== undefined ? `?lat=${lat}&lon=${lon}` : "";
    const res = await fetch(`/api/weather${q}`, { headers: UI_HEADERS });
    return res.ok ? asWeather(await readJson(res)) : null;
  } catch {
    return null;
  }
}

export function initWeather(): void {
  const host = find(document, "[data-weather]");
  const badge = host && (host.matches(".weather-badge") ? host : find(host, ".weather-badge"));
  if (!host || !badge) return;
  const fixed = host.dataset.weather === "fixed";

  let weather: Weather | null = null;
  let location: SavedLocation | null = fixed ? null : readSavedLocation();

  const render = (): void => {
    const time = h("span", { class: "weather-time" }, formatTime(new Date()));
    if (!weather || weather.label === null) {
      replaceChildren(badge, time);
      return;
    }
    const sep = (): HTMLElement => h("span", { class: "weather-sep" }, "·");
    replaceChildren(
      badge,
      h("span", { class: "weather-icon" }, weather.icon),
      h("span", { class: "weather-label" }, weather.label),
      weather.temperature !== null && h("span", { class: "weather-temp" }, `${weather.temperature}°C`),
      weather.city && sep(),
      weather.city && h("span", { class: "weather-city" }, weather.city),
      sep(),
      time,
    );
  };

  const refresh = async (): Promise<void> => {
    weather = await fetchWeather(location?.lat, location?.lon);
    render();
  };

  render();
  void refresh();
  window.setInterval(render, TICK_MS);
  window.setInterval(() => void refresh(), POLL_MS);

  if (!fixed) {
    host.addEventListener("click", () =>
      openLocationPicker((loc) => {
        saveLocation(loc);
        location = loc;
        void refresh();
      }),
    );
  }
}
