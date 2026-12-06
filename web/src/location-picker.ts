/**
 * The "set location" dialog of the weather badge (was LocationPicker in
 * components/WeatherBadge.tsx): use the device position, or pick a country
 * and search a city (`/api/location`), then confirm GPS or the city's
 * coordinates.
 */

import { UI_HEADERS, find, h, isRecord, readJson, replaceChildren } from "./dom";
import { fetchWeather } from "./weather";

export type SavedLocation = { lat: number; lon: number; city: string };
type Country = { name: string; iso2: string };
type City = { name: string; admin1: string | null; lat: number; lon: number };
type GeoStatus = "idle" | "asking" | "granted" | "denied";

function requestGeo(): Promise<GeolocationCoordinates | null> {
  return new Promise((resolve) => {
    if (!navigator.geolocation) {
      resolve(null);
      return;
    }
    navigator.geolocation.getCurrentPosition((p) => resolve(p.coords), () => resolve(null), { timeout: 8_000 });
  });
}

function asCountries(value: unknown): Country[] {
  if (!Array.isArray(value)) return [];
  return value.filter(isRecord).flatMap((c) =>
    typeof c.name === "string" && typeof c.iso2 === "string" ? [{ name: c.name, iso2: c.iso2 }] : [],
  );
}

function asCities(value: unknown): City[] {
  if (!Array.isArray(value)) return [];
  return value.filter(isRecord).flatMap((c) =>
    typeof c.name === "string" && typeof c.lat === "number" && typeof c.lon === "number"
      ? [{ name: c.name, admin1: typeof c.admin1 === "string" ? c.admin1 : null, lat: c.lat, lon: c.lon }]
      : [],
  );
}

const cityLabel = (c: City): string => `${c.name}${c.admin1 ? `, ${c.admin1}` : ""}`;

export function openLocationPicker(onApply: (loc: SavedLocation) => void): void {
  const anchor = find(document, "[data-weather]");
  if (!anchor || find(document, ".location-overlay")) return;

  let countries: Country[] = [];
  let country: Country | null = null;
  let chosen: City | null = null;
  let geo: GeoStatus = "idle";
  let error: string | null = null;
  let debounce: number | undefined;

  const body = h("div", { class: "location-body" });
  const closeButton = h("button", { type: "button", class: "location-close" }, "esc");
  const overlay = h(
    "div",
    { class: "location-overlay" },
    h(
      "div",
      { class: "location-panel", role: "dialog", "aria-modal": "true", "aria-label": "Set location" },
      h("div", { class: "location-header" }, h("span", { class: "location-title" }, "set location"), closeButton),
      body,
    ),
  );
  const close = (): void => overlay.remove();
  closeButton.addEventListener("click", close);
  overlay.addEventListener("click", (e) => {
    if (e.target === e.currentTarget) close();
  });

  // Search step: these nodes stay, so the input keeps its focus and text.
  const geoButton = h("button", { type: "button", class: "location-geo-btn" });
  const select = h("select", { class: "location-select", id: "location-country" });
  const input = h("input", { class: "location-input", id: "location-city", type: "text", autocomplete: "off" });
  const wrap = h("div", { class: "location-search-wrap" }, input);
  const search = [
    geoButton,
    h("div", { class: "location-divider" }, h("span", {}, "or search")),
    h("label", { class: "location-label", for: "location-country" }, "country"),
    select,
    h("label", { class: "location-label", for: "location-city" }, "city or prefecture"),
    wrap,
  ];

  const showSuggestions = (loading: boolean, cities: City[]): void => {
    while (input.nextSibling) input.nextSibling.remove();
    if (loading) input.after(h("span", { class: "location-spinner" }, "…"));
    if (cities.length === 0) return;
    const items = cities.map((c) => {
      const button = h(
        "button",
        { type: "button", class: "location-suggestion" },
        h("span", { class: "suggestion-name" }, c.name),
        c.admin1 && h("span", { class: "suggestion-admin" }, c.admin1),
      );
      button.addEventListener("click", () => {
        chosen = c;
        input.value = cityLabel(c);
        geo = "idle";
        render();
      });
      return h("li", {}, button);
    });
    wrap.append(h("ul", { class: "location-suggestions" }, ...items));
  };

  const renderSearch = (): void => {
    geoButton.disabled = geo === "asking";
    geoButton.textContent = geo === "asking" ? "requesting…" : "⊙ use my current location";
    input.disabled = !country;
    input.placeholder = country ? "type to search…" : "select a country first";
    replaceChildren(
      select,
      h("option", { value: "" }, "select country"),
      ...countries.map((c) => h("option", { value: c.name, selected: c.name === country?.name }, c.name)),
    );
  };

  const renderConfirm = (city: City): HTMLElement => {
    const gps = h(
      "button",
      { type: "button", class: "location-geo-btn", disabled: geo === "asking" || geo === "granted" },
      geo === "asking"
        ? "requesting…"
        : geo === "granted"
          ? "granted ✓"
          : geo === "denied"
            ? "denied — use city →"
            : "⊙ allow GPS",
    );
    const apply = h("button", { type: "button", class: "location-apply" }, "use city coordinates");
    const back = h("button", { type: "button", class: "location-back" }, "← back");
    gps.addEventListener("click", async () => {
      geo = "asking";
      error = null;
      render();
      const coords = await requestGeo();
      geo = coords ? "granted" : "denied";
      render();
      if (coords) onApply({ lat: coords.latitude, lon: coords.longitude, city: city.name });
      if (coords) close();
    });
    apply.addEventListener("click", () => {
      apply.disabled = true;
      apply.textContent = "saving…";
      onApply({ lat: city.lat, lon: city.lon, city: city.name });
      close();
    });
    back.addEventListener("click", () => {
      chosen = null;
      input.value = "";
      render();
    });
    return h(
      "div",
      { class: "location-confirm" },
      h("p", { class: "location-confirm-label" }, "selected"),
      h("p", { class: "location-confirm-city" }, cityLabel(city)),
      h("p", { class: "location-confirm-hint" }, "Allow GPS for your exact position, or use the city coordinates."),
      h("div", { class: "location-confirm-actions" }, gps, apply),
      back,
    );
  };

  function render(): void {
    const errorNode = error ? h("p", { class: "location-error" }, error) : null;
    if (chosen) {
      replaceChildren(body, errorNode, renderConfirm(chosen));
    } else {
      renderSearch();
      replaceChildren(body, errorNode, ...search);
    }
  }

  geoButton.addEventListener("click", async () => {
    geo = "asking";
    error = null;
    render();
    const coords = await requestGeo();
    if (!coords) {
      geo = "denied";
      error = "Location access denied. Search for a city instead.";
      render();
      return;
    }
    geo = "granted";
    const weather = await fetchWeather(coords.latitude, coords.longitude);
    onApply({ lat: coords.latitude, lon: coords.longitude, city: weather?.city ?? "" });
    close();
  });

  select.addEventListener("change", () => {
    country = countries.find((c) => c.name === select.value) ?? null;
    input.value = "";
    showSuggestions(false, []);
    renderSearch();
  });

  input.addEventListener("input", () => {
    const value = input.value;
    chosen = null;
    showSuggestions(false, []);
    window.clearTimeout(debounce);
    if (value.length < 2 || !country) return;
    const iso2 = country.iso2;
    debounce = window.setTimeout(async () => {
      showSuggestions(true, []);
      try {
        const res = await fetch(`/api/location?type=search&query=${encodeURIComponent(value)}&iso2=${iso2}`, {
          headers: UI_HEADERS,
        });
        showSuggestions(false, asCities(await readJson(res)));
      } catch {
        showSuggestions(false, []); // Suggestions are optional.
      }
    }, 320);
  });

  render();
  anchor.after(overlay);
  fetch("/api/location?type=countries", { headers: UI_HEADERS })
    .then(readJson)
    .then((data) => {
      countries = asCountries(data);
      if (!chosen) renderSearch();
    })
    .catch(() => {
      error = "Could not load countries.";
      render();
    });
}
