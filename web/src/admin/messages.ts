/**
 * The admin's error and notice lines (`.admin-error`, `.admin-notice`), at
 * the same places as before: link errors under the header; category errors
 * and notices under "Create category", notices also under "Edit
 * categories". A notice disappears after 2 s.
 */

import { find, h } from "../dom";

const NOTICE_MS = 2000;

function place(anchor: Element | null, cls: string, key: string, text: string | null): void {
  const parent = anchor?.parentElement;
  if (!anchor || !parent) return;
  parent.querySelector(`:scope > [data-message="${key}"]`)?.remove();
  if (text) anchor.after(h("p", { class: cls, "data-message": key, role: "status" }, text));
}

const title = (section: string): Element | null =>
  find(document, `[data-section="${section}"] .admin-section-title`);

export function linkError(text: string | null): void {
  place(find(document, ".admin-header"), "admin-error", "link-error", text);
}

export function categoryError(text: string | null): void {
  // Right under the title: above a notice, as before.
  place(title("create-category"), "admin-error", "category-error", text);
}

let noticeTimer: number | undefined;

export function categoryNotice(text: string): void {
  const show = (value: string | null): void => {
    for (const section of ["create-category", "edit-categories"]) {
      const anchor = title(section);
      anchor?.parentElement?.querySelector(':scope > [data-message="notice"]')?.remove();
      if (!value || !anchor) continue;
      // Under "Create category" the notice comes after any error.
      const error = anchor.parentElement?.querySelector(':scope > [data-message="category-error"]');
      (error ?? anchor).after(h("p", { class: "admin-notice", "data-message": "notice", role: "status" }, value));
    }
  };
  show(text);
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => show(null), NOTICE_MS);
}
