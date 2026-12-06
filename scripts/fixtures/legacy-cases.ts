/**
 * Inputs of `scripts/gen-legacy-fixtures.ts`: the rows loaded into a scratch
 * Postgres, the legacy API requests replayed against the Next.js routes,
 * and the canned upstream answers (Open-Meteo, Nominatim, CountriesNow)
 * that a mocked `fetch` returns. The Rust Worker replays the same requests
 * with the same upstream answers and must answer byte for byte the same.
 */

export const SEEDED = [
  { name: "AI & ML", slug: "ai-ml" },
  { name: "Technology", slug: "technology" },
  { name: "Africa", slug: "africa" },
  { name: "Geopolitics & Politics", slug: "geopolitics" },
  { name: "Business & Finance", slug: "business" },
  { name: "Science", slug: "science" },
  { name: "Philosophy & Culture", slug: "philosophy" },
  { name: "Japan", slug: "japan" },
  { name: "Design & UX", slug: "design" },
  { name: "Tools & Products", slug: "tools" },
  { name: "Books & Writing", slug: "books" },
  { name: "Other", slug: "other" },
];

/** Added by the owner later: not seeded, one with a non-ASCII name. */
export const CUSTOM = [
  { name: "Cooking & Food", slug: "cooking" },
  { name: "日本語 & Café", slug: "nihongo" },
];

export type Row = {
  url: string;
  title: string;
  description: string | null;
  category: string;
  tags?: string[];
  createdAt: string;
  /** Rename after saving, so the stored slug no longer matches the title. */
  renameTo?: string;
};

/** Times are Postgres `timestamptz` input; several have microseconds. */
export const ROWS: Row[] = [
  {
    url: "https://tenki.jp/forecast/3/16/",
    title: "東京の天気予報 — 週間",
    description: "今日は晴れ。明日は雨。東京都の天気",
    category: "japan",
    createdAt: "2026-03-01 10:20:30.123456+00",
  },
  {
    url: "https://example.fr/cafe",
    title: "Café Crème: L'Été à Paris",
    description: "Une journée à Montréal — ÉTÉ",
    category: "philosophy",
    createdAt: "2026-03-02 08:00:00.999999+00",
  },
  {
    url: "https://developers.cloudflare.com/d1/",
    title: "Cloudflare D1 docs",
    description: null,
    category: "technology",
    createdAt: "2026-03-03 00:00:00+00",
  },
  {
    url: "https://doc.rust-lang.org/book/",
    title: "Rust — The Book",
    description: "Tabs\there, a new\nline, a backslash C:\\path and a 'quote' \"double\"",
    category: "technology",
    tags: ["technology", "rust lang", 'with "quote"', "comma, here", "{braces}"],
    createdAt: "2026-02-28 23:59:59.5+09",
  },
  {
    url: "mailto:someone@example.com",
    title: "Email me",
    description: "A row the newer core rules reject (non-http URL)",
    category: "other",
    createdAt: "2026-01-15 12:00:00.000001+00",
  },
  {
    url: "https://launch.example.com/notes?utm=1#top",
    title: "🚀 Launch notes",
    description: "Ünïcödé ＦＵＬＬＷＩＤＴＨ text",
    category: "tools",
    createdAt: "2026-03-04 06:07:08.090807+00",
  },
  {
    url: "https://de.example.org/strasse",
    title: "ÜBER Große Straße",
    description: "Groß und klein",
    category: "other",
    createdAt: "2026-03-05 23:59:59.999+00",
  },
  {
    url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    title: "A video",
    description: "YouTube video by Someone",
    category: "other",
    createdAt: "2026-03-06 01:02:03.4+05:30",
    renameTo: "A renamed video",
  },
  {
    url: "https://cooking.example.com/ramen",
    title: "Ramen at home (ラーメン)",
    description: "Broth, tare, noodles: 100% homemade_style",
    category: "cooking",
    createdAt: "2026-03-07 07:07:07.070707+00",
  },
  {
    url: "https://news.example.com/africa",
    title: "Africa tech roundup",
    description: "",
    category: "africa",
    createdAt: "2025-12-31 23:59:59.999999+00",
  },
];

/** A row saved and then deleted: the id sequence runs ahead of the max id. */
export const DELETED_ROW: Row = {
  url: "https://deleted.example.com/",
  title: "Deleted later",
  description: null,
  category: "other",
  createdAt: "2026-03-08 00:00:00+00",
};

export type Upstream = Record<string, { status: number; body: string } | "throw">;

export type LegacyCase = {
  name: string;
  path: string;
  env?: Record<string, string>;
  upstream?: Upstream;
};

const meteo = (lat: string, lon: string) =>
  `https://api.open-meteo.com/v1/forecast?latitude=${lat}&longitude=${lon}&current=temperature_2m,weathercode&timezone=auto`;
const nominatim = (lat: string, lon: string) =>
  `https://nominatim.openstreetmap.org/reverse?lat=${lat}&lon=${lon}&format=json`;
const COUNTRIES_URL = "https://countriesnow.space/api/v0.1/countries/iso";
const geocode = (q: string) =>
  `https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(q)}&count=20&language=en&format=json`;

const COUNTRY_NAMES = [
  "Zambia", "Åland Islands", "United States", "Côte d'Ivoire", "Curaçao", "Cuba", "Guinea-Bissau",
  "Guinea", "Saint Helena", "Saint Barthélemy", "Saint-Martin", "St. Lucia", "United Kingdom",
  "Japan", "Réunion", "Bosnia and Herzegovina", "Congo (Kinshasa)", "Congo", "Türkiye",
  "Afghanistan", "South Africa", "São Tomé and Príncipe", "Timor-Leste", "Viet Nam", "Åruba Test",
];
const countries = JSON.stringify({
  error: false,
  msg: "countries and ISO codes retrieved",
  data: COUNTRY_NAMES.map((name, i) => ({ name, Iso2: String.fromCharCode(65 + (i % 26)) + "X", Iso3: "XXX" })),
});

const places = JSON.stringify({
  results: [
    { name: "Tokyo", admin1: "Tokyo", latitude: 35.6895, longitude: 139.69171, country_code: "JP" },
    { name: "Tokyo Bay", latitude: 35.5, longitude: 139.8, country_code: "jp" },
    { name: "Tokyo", admin1: "Ohio", latitude: 40, longitude: -83.0, country_code: "US" },
    ...Array.from({ length: 9 }, (_, i) => ({
      name: `Tōkyō ${i}`,
      admin1: "Kantō",
      latitude: 35 + i / 10,
      longitude: 139.1 + i * 0.01,
      country_code: "JP",
    })),
  ],
});

export const CASES: LegacyCase[] = [
  { name: "resources_default", path: "/api/resources" },
  { name: "resources_page", path: "/api/resources?limit=3&offset=2" },
  { name: "resources_limit_capped", path: "/api/resources?limit=500" },
  { name: "resources_limit_zero", path: "/api/resources?limit=0" },
  { name: "resources_category", path: "/api/resources?category=japan" },
  { name: "resources_category_custom", path: "/api/resources?category=cooking" },
  { name: "resources_category_missing", path: "/api/resources?category=nope" },
  { name: "resources_q_accent", path: "/api/resources?q=caf%C3%A9" },
  { name: "resources_q_accent_upper", path: "/api/resources?q=CAF%C3%89" },
  { name: "resources_q_japanese", path: "/api/resources?q=%E6%9D%B1%E4%BA%AC" },
  { name: "resources_q_one_kanji", path: "/api/resources?q=%E5%A4%A9" },
  { name: "resources_q_ascii_case", path: "/api/resources?q=d1" },
  { name: "resources_q_description", path: "/api/resources?q=montr%C3%A9al" },
  { name: "resources_q_eszett", path: "/api/resources?q=GROSSE" },
  { name: "resources_q_umlaut", path: "/api/resources?q=%C3%BCber" },
  { name: "resources_q_wins_over_category", path: "/api/resources?q=rust&category=japan" },
  { name: "resources_q_empty", path: "/api/resources?q=&category=other" },
  { name: "resources_q_none", path: "/api/resources?q=zzzz" },
  { name: "categories", path: "/api/categories" },
  { name: "weather_no_location", path: "/api/weather" },
  {
    name: "weather_ok",
    path: "/api/weather?lat=35.68&lon=139.69",
    upstream: {
      [meteo("35.68", "139.69")]: { status: 200, body: '{"current":{"temperature_2m":12.5,"weathercode":61}}' },
      [nominatim("35.68", "139.69")]: { status: 200, body: '{"address":{"city":"Tokyo","county":"X"}}' },
    },
  },
  {
    name: "weather_env_default_negative_zero",
    path: "/api/weather",
    env: { WEATHER_LAT: "64.1", WEATHER_LON: "-21.9" },
    upstream: {
      [meteo("64.1", "-21.9")]: { status: 200, body: '{"current":{"temperature_2m":-0.4,"weathercode":73}}' },
      [nominatim("64.1", "-21.9")]: { status: 200, body: '{"address":{"town":"Reykjavík"}}' },
    },
  },
  {
    name: "weather_city_fails_unknown_code",
    path: "/api/weather?lat=1&lon=2",
    upstream: {
      [meteo("1", "2")]: { status: 200, body: '{"current":{"temperature_2m":-2.5,"weathercode":42}}' },
      [nominatim("1", "2")]: { status: 503, body: "busy" },
    },
  },
  {
    name: "weather_meteo_fails",
    path: "/api/weather?lat=1&lon=3",
    upstream: {
      [meteo("1", "3")]: { status: 500, body: "{}" },
      [nominatim("1", "3")]: "throw",
    },
  },
  {
    name: "location_countries",
    path: "/api/location?type=countries",
    upstream: { [COUNTRIES_URL]: { status: 200, body: countries } },
  },
  {
    name: "location_countries_fails",
    path: "/api/location?type=countries",
    upstream: { [COUNTRIES_URL]: { status: 429, body: "{}" } },
  },
  {
    name: "location_search",
    path: "/api/location?type=search&query=T%C5%8Dky%C5%8D%20bay&iso2=jp",
    upstream: { [geocode("Tōkyō bay")]: { status: 200, body: places } },
  },
  {
    name: "location_search_upstream_error",
    path: "/api/location?type=search&query=Tokyo&iso2=JP",
    upstream: { [geocode("Tokyo")]: { status: 500, body: "" } },
  },
  {
    name: "location_search_throws",
    path: "/api/location?type=search&query=Osaka&iso2=JP",
    upstream: { [geocode("Osaka")]: "throw" },
  },
  { name: "location_search_short", path: "/api/location?type=search&query=T&iso2=JP" },
  { name: "location_unknown_type", path: "/api/location?type=nope" },
];

/** The `generatedAt` of the OKF bundle fixture. */
export const OKF_GENERATED_AT = "2026-12-06T01:02:03.456Z";
