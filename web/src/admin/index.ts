/** The admin page (was components/AdminDashboard.tsx). */

import { find } from "../dom";
import { initCategories } from "./categories";
import { initLinks } from "./links";

export function initAdmin(): void {
  if (!find(document, "[data-admin]")) return;
  initLinks();
  initCategories();
}
