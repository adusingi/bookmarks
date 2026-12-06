/**
 * Capture (ticket 04): small enhancements of `/capture` and `/save`. Both
 * pages work without this script.
 *
 * - `/save` after a save: close the window (the bookmarklet opened it), or
 *   say that the reader can close it when the browser refuses.
 * - `/capture`: copy buttons for the code blocks, and a hint when the
 *   bookmarklet button is clicked instead of dragged.
 */

import { find, findAll } from "./dom";

/** How long the saved message stays before the window closes. */
const CLOSE_AFTER_MS = 1200;

export function initCapture(): void {
  initSaveDone();
  initCopyButtons();
  initBookmarkletHint();
}

function initSaveDone(): void {
  const done = find(document, "[data-save-done]");
  if (!done) return;
  const note = find(done, "[data-close-note]");
  if (note) note.textContent = "This window closes in a moment.";
  window.setTimeout(() => {
    window.close();
    // Browsers only close windows that a script opened. When this one
    // stays, say so.
    window.setTimeout(() => {
      if (!window.closed && note) note.textContent = "You can close this window now.";
    }, 200);
  }, CLOSE_AFTER_MS);
}

function initCopyButtons(): void {
  for (const button of findAll<HTMLButtonElement>(document, "[data-copy]")) {
    const source = document.getElementById(button.dataset.copy ?? "");
    if (!source || !navigator.clipboard) continue;
    button.hidden = false;
    button.addEventListener("click", () => {
      navigator.clipboard.writeText(source.textContent ?? "").then(
        () => flash(button, "Copied"),
        () => flash(button, "Copy failed"),
      );
    });
  }
}

function flash(button: HTMLButtonElement, label: string): void {
  button.textContent = label;
  button.classList.add("admin-btn-saved");
  window.setTimeout(() => {
    button.textContent = "Copy";
    button.classList.remove("admin-btn-saved");
  }, 1500);
}

function initBookmarkletHint(): void {
  const link = find<HTMLAnchorElement>(document, "[data-bookmarklet]");
  const note = find(document, "[data-bookmarklet-note]");
  if (!link || !note) return;
  link.addEventListener("click", (event) => {
    event.preventDefault();
    note.textContent = "Drag it to the bookmarks bar, then click it there on any page.";
    note.classList.add("capture-drag-note-active");
  });
}
