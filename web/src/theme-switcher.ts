/**
 * The theme switcher in the board footer (was components/ThemeSwitcher.tsx):
 * a button with the current theme, and a panel to preview (hover, arrow
 * keys) and apply (click, Enter) a theme. The choice is kept in
 * localStorage; the inline <head> script applies it before the first paint.
 */

import { find, findAll, h } from "./dom";
import { DEFAULT_THEME_ID, getThemeById, themes, THEME_STORAGE_KEY, type ThemeDefinition } from "./themes";

function preview(themeId: string): void {
  document.documentElement.dataset.theme = getThemeById(themeId).id;
}

function apply(themeId: string): void {
  preview(themeId);
  try {
    window.localStorage.setItem(THEME_STORAGE_KEY, themeId);
  } catch {
    // Private mode or storage disabled: the theme still applies to this page.
  }
}

function initialThemeId(): string {
  let stored: string | null = null;
  try {
    stored = window.localStorage.getItem(THEME_STORAGE_KEY);
  } catch {
    stored = null;
  }
  return getThemeById(stored || document.documentElement.dataset.theme || DEFAULT_THEME_ID).id;
}

const indexOf = (id: string): number => Math.max(0, themes.findIndex((t) => t.id === id));

export function initThemeSwitcher(): void {
  const trigger = find<HTMLButtonElement>(document, ".theme-trigger");
  const label = trigger && find(trigger, ".theme-trigger-label");
  if (!trigger || !label) return;

  let current = initialThemeId();
  let highlighted = indexOf(current);
  let overlay: HTMLElement | null = null;
  label.textContent = getThemeById(current).label;

  const close = (): void => {
    preview(current);
    overlay?.remove();
    overlay = null;
    window.removeEventListener("keydown", onKeyDown);
  };

  const choose = (index: number): void => {
    const theme = themes[index];
    if (!theme) return;
    apply(theme.id);
    current = theme.id;
    highlighted = index;
    label.textContent = theme.label;
    overlay?.remove();
    overlay = null;
    window.removeEventListener("keydown", onKeyDown);
  };

  const move = (step: number): void => {
    highlighted = (highlighted + step + themes.length) % themes.length;
    const theme = themes[highlighted];
    if (theme) preview(theme.id);
    render();
  };

  function onKeyDown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      move(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      move(-1);
    } else if (event.key === "Enter") {
      event.preventDefault();
      choose(highlighted);
    }
  }

  const option = (theme: ThemeDefinition): HTMLButtonElement => {
    const index = indexOf(theme.id);
    const button = h(
      "button",
      {
        type: "button",
        role: "option",
        "aria-selected": String(theme.id === current),
        class: "theme-option",
        "data-highlighted": String(highlighted === index),
        "data-index": index,
      },
      h("span", {}, theme.label),
      theme.id === current ? h("span", {}, "✓") : null,
    );
    button.addEventListener("mouseenter", () => {
      preview(theme.id);
      highlighted = index;
      render();
    });
    button.addEventListener("click", () => choose(index));
    return button;
  };

  const groups = (): HTMLElement[] =>
    (["dark", "light"] as const).map((group) =>
      h(
        "div",
        { class: "theme-group-block" },
        h("div", { class: "theme-separator" }, h("span", {}, group)),
        h(
          "div",
          { class: "theme-options", role: "listbox", "aria-label": `${group} themes` },
          ...themes.filter((t) => t.group === group).map(option),
        ),
      ),
    );

  /** Move the highlight (the options themselves stay in place). */
  function render(): void {
    for (const button of overlay ? findAll(overlay, ".theme-option") : []) {
      button.dataset.highlighted = String(button.dataset.index === String(highlighted));
    }
  }

  const open = (): void => {
    highlighted = indexOf(current);
    const closeButton = h("button", { type: "button", class: "theme-close" }, "esc close");
    closeButton.addEventListener("click", close);
    const panel = h(
      "div",
      { class: "theme-panel" },
      h(
        "div",
        { class: "theme-panel-header" },
        h("div", { class: "theme-panel-title" }, "settings"),
        h("div", { class: "theme-panel-tab" }, "theme"),
      ),
      h("div", { class: "theme-group" }, ...groups()),
      h("div", { class: "theme-footer" }, h("span", {}, "↑↓ select"), h("span", {}, "↵ apply"), closeButton),
    );
    panel.addEventListener("mouseleave", () => preview(current));
    overlay = h(
      "div",
      { class: "theme-overlay", role: "dialog", "aria-modal": "true", "aria-label": "Theme switcher" },
      panel,
    );
    overlay.addEventListener("click", (event) => {
      if (event.target === event.currentTarget) close();
    });
    trigger.after(overlay);
    window.addEventListener("keydown", onKeyDown);
  };

  trigger.addEventListener("click", () => (overlay ? close() : open()));
}
