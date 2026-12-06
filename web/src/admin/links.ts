/** The links table of the admin: save a title/category, delete a link. */

import { find, findAll } from "../dom";
import { call } from "./api";
import { linkError } from "./messages";

const SAVED_MS = 2000;

function setBusy(row: HTMLElement, busy: boolean): void {
  for (const button of findAll<HTMLButtonElement>(row, "button")) button.disabled = busy;
}

function updateCount(): void {
  const count = find(document, "[data-link-count]");
  if (count) count.textContent = String(findAll(document, ".admin-table tbody tr").length);
}

async function save(row: HTMLElement, button: HTMLButtonElement): Promise<void> {
  const id = row.dataset.id ?? "";
  const title = find<HTMLInputElement>(row, 'input[name="title"]')?.value ?? "";
  const categorySlug = find<HTMLSelectElement>(row, 'select[name="category"]')?.value ?? "";
  setBusy(row, true);
  button.textContent = "…";
  linkError(null);
  const res = await call("PATCH", `/api/v1/bookmarks/${id}`, { title, categorySlug }, "Save failed");
  setBusy(row, false);
  if (!res.ok) {
    button.textContent = "Save";
    linkError(`#${id}: ${res.message}`);
    return;
  }
  button.textContent = "✓";
  button.classList.add("admin-btn-saved");
  window.setTimeout(() => {
    button.textContent = "Save";
    button.classList.remove("admin-btn-saved");
  }, SAVED_MS);
}

async function remove(row: HTMLElement, button: HTMLButtonElement): Promise<void> {
  const id = row.dataset.id ?? "";
  if (!window.confirm(`Delete link #${id}?`)) return;
  setBusy(row, true);
  button.textContent = "…";
  linkError(null);
  const res = await call("DELETE", `/api/v1/bookmarks/${id}`, undefined, "Delete failed");
  if (!res.ok) {
    setBusy(row, false);
    button.textContent = "Del";
    linkError(`#${id}: ${res.message}`);
    return;
  }
  row.remove();
  updateCount();
}

export function initLinks(): void {
  for (const row of findAll(document, ".admin-table tbody tr[data-id]")) {
    const saveButton = find<HTMLButtonElement>(row, '[data-action="save-link"]');
    const deleteButton = find<HTMLButtonElement>(row, '[data-action="delete-link"]');
    saveButton?.addEventListener("click", () => void save(row, saveButton));
    deleteButton?.addEventListener("click", () => void remove(row, deleteButton));
  }
}
