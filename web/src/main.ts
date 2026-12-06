/**
 * The browser script of the Worker's pages (ticket 03): small enhancements
 * on server-rendered HTML. Each part starts only when its markup is there.
 */

import "./styles/main.css";
import "virtual:themes.css";
import { initAdmin } from "./admin";
import { initBoard } from "./board";
import { initCapture } from "./capture";
import { initThemeSwitcher } from "./theme-switcher";
import { initWeather } from "./weather";

initBoard();
initWeather();
initThemeSwitcher();
initAdmin();
initCapture();
