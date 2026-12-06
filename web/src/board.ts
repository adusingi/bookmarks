/**
 * The board's links (was components/ResourceList.tsx). The server renders
 * every link and filter; the ones not shown carry `hidden`. Without
 * JavaScript the filters submit a GET form (`?category=`); with it they
 * filter in place, like the old React state:
 *
 * - a filter shows its links (clicking the active one shows all again) and
 *   closes the mobile menu;
 * - "+N more" shows the other filters;
 * - the mobile toggle opens and closes the filter menu;
 * - "share" uses the share sheet, or copies the link;
 * - dates are rewritten in the reader's time zone.
 */

import { find, findAll } from "./dom";

const CLOSE_ICON =
  '<svg width="14" height="14" viewBox="0 0 14 14" fill="currentColor"><path d="M1 1l12 12M13 1L1 13" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round"></path></svg>';
const MENU_ICON =
  '<svg width="14" height="14" viewBox="0 0 14 14" fill="none"><rect y="1" width="14" height="1.5" rx="0.75" fill="currentColor"></rect><rect y="6.25" width="14" height="1.5" rx="0.75" fill="currentColor"></rect><rect y="11.5" width="14" height="1.5" rx="0.75" fill="currentColor"></rect></svg>';

const DATE_FORMAT: Intl.DateTimeFormatOptions = { day: "2-digit", month: "short" };

/** "05 Dec" in the reader's time zone (the server wrote it in UTC). */
function localDates(): void {
  for (const time of findAll<HTMLTimeElement>(document, ".link-meta time[datetime]")) {
    // Stored times have microseconds; Date parses milliseconds.
    const date = new Date(time.dateTime.replace(/(\.\d{3})\d+/, "$1"));
    if (!Number.isNaN(date.getTime())) time.textContent = date.toLocaleDateString("en-GB", DATE_FORMAT);
  }
}

async function share(url: string, title: string): Promise<void> {
  try {
    if (typeof navigator.share === "function") {
      await navigator.share({ title, url });
    } else {
      await navigator.clipboard.writeText(url);
    }
  } catch {
    // Cancelled or not allowed: nothing to do.
  }
}

export function initBoard(): void {
  const sidebar = find(document, ".board-sidebar");
  const toggle = find<HTMLButtonElement>(document, ".sidebar-toggle");
  if (!sidebar || !toggle) return;
  localDates();

  const filters = findAll<HTMLButtonElement>(sidebar, "[data-filter]");
  const links = findAll(document, ".link-card[data-category]");
  const categoryName = new Map(filters.map((b) => [b.dataset.filter ?? "", find(b, "span")?.textContent ?? ""]));
  let active: string | null = filters.find((b) => b.dataset.active === "true")?.dataset.filter || null;
  let open = sidebar.dataset.open === "true";

  const render = (): void => {
    for (const button of filters) {
      const slug = button.dataset.filter || null;
      button.dataset.active = String(slug === active);
    }
    for (const link of links) link.hidden = active !== null && link.dataset.category !== active;
    sidebar.dataset.open = String(open);
    toggle.setAttribute("aria-expanded", String(open));
    const icon = find(toggle, ".sidebar-toggle-bars");
    if (icon) icon.innerHTML = open ? CLOSE_ICON : MENU_ICON;
    const label = find(toggle, ".sidebar-toggle-label");
    if (label) label.textContent = active ? (categoryName.get(active) ?? "Filters") : "All links";
  };

  for (const button of filters) {
    button.addEventListener("click", (event) => {
      event.preventDefault();
      const slug = button.dataset.filter || null;
      active = slug === null || slug === active ? null : slug;
      open = false;
      const url = active ? `/?category=${encodeURIComponent(active)}` : "/";
      window.history.replaceState(null, "", url);
      render();
    });
  }

  find(sidebar, "[data-filter-more]")?.addEventListener("click", (event) => {
    event.preventDefault();
    for (const button of filters) button.hidden = false;
    (event.currentTarget as HTMLElement).remove();
  });

  toggle.addEventListener("click", () => {
    open = !open;
    render();
  });

  for (const button of findAll(document, ".share-button")) {
    button.addEventListener("click", () => {
      const link = button.closest(".link-row")?.querySelector<HTMLAnchorElement>(".link-title");
      if (link) void share(link.href, link.textContent ?? "");
    });
  }
}
