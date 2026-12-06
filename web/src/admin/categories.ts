/**
 * Categories in the admin: create one, rename one. The list and every
 * link's category menu stay sorted by name (`localeCompare`, as before).
 */

import { find, findAll, h } from "../dom";
import { call, isCategory, type Category } from "./api";
import { categoryError, categoryNotice } from "./messages";

const list = (): HTMLElement | null => find(document, ".admin-category-list");

function input(root: ParentNode, name: string): HTMLInputElement | null {
  return find<HTMLInputElement>(root, `input[name="${name}"]`);
}

function draft(root: ParentNode): { name: string; slug: string } | null {
  const name = input(root, "name")?.value.trim() ?? "";
  const slug = input(root, "slug")?.value.trim().toLowerCase() ?? "";
  return name && slug ? { name, slug } : null;
}

const byName = (a: { name: string }, b: { name: string }): number => a.name.localeCompare(b.name);

function sortRows(): void {
  const parent = list();
  if (!parent) return;
  const rows = findAll(parent, ".admin-category-row").map((row) => ({
    row,
    name: input(row, "name")?.dataset.saved ?? input(row, "name")?.value ?? "",
  }));
  rows.sort(byName);
  parent.append(...rows.map((r) => r.row));
}

/** Add or rename the category's option in every link's menu. */
function syncOptions(category: Category, oldSlug: string | null): void {
  for (const select of findAll<HTMLSelectElement>(document, ".admin-select")) {
    let option = oldSlug === null ? null : find<HTMLOptionElement>(select, `option[value="${CSS.escape(oldSlug)}"]`);
    if (!option) {
      option = h("option", {});
      select.append(option);
    }
    option.value = category.slug;
    option.textContent = category.name;
    const options = Array.from(select.options).map((o) => ({ o, name: o.textContent ?? "" }));
    options.sort(byName);
    const selected = select.value;
    select.append(...options.map((x) => x.o));
    select.value = selected;
  }
}

function row(category: Category): HTMLElement {
  const field = (label: string, name: string, value: string): HTMLElement =>
    h(
      "label",
      { class: "admin-label" },
      h("span", {}, label),
      h("input", { class: "admin-input", name, value, autocomplete: "off", "data-saved": name === "name" ? value : null }),
    );
  const el = h(
    "div",
    { class: "admin-category-row", "data-id": category.id },
    field("Name", "name", category.name),
    field("Slug", "slug", category.slug),
    h("button", { type: "button", class: "admin-btn", "data-action": "save-category" }, "Save"),
  );
  bindRow(el);
  return el;
}

async function save(rowEl: HTMLElement, button: HTMLButtonElement): Promise<void> {
  const id = rowEl.dataset.id ?? "";
  const values = draft(rowEl);
  if (!values) {
    categoryError("Name and slug are required.");
    return;
  }
  button.disabled = true;
  button.textContent = "Saving…";
  categoryError(null);
  const res = await call<unknown>("PATCH", `/api/v1/categories/${id}`, values, `Category #${id} update failed.`);
  button.disabled = false;
  button.textContent = "Save";
  if (!res.ok || !isCategory(res.data)) {
    categoryError(res.ok ? `Category #${id} update failed.` : res.message);
    return;
  }
  const updated = res.data;
  const nameInput = input(rowEl, "name");
  const slugInput = input(rowEl, "slug");
  const oldSlug = slugInput?.dataset.saved ?? slugInput?.defaultValue ?? null;
  if (nameInput) {
    nameInput.value = updated.name;
    nameInput.dataset.saved = updated.name;
  }
  if (slugInput) {
    slugInput.value = updated.slug;
    slugInput.dataset.saved = updated.slug;
  }
  syncOptions(updated, oldSlug);
  sortRows();
  categoryNotice(`Saved: ${updated.name}`);
}

function bindRow(rowEl: HTMLElement): void {
  const button = find<HTMLButtonElement>(rowEl, '[data-action="save-category"]');
  button?.addEventListener("click", () => void save(rowEl, button));
}

async function create(section: HTMLElement, button: HTMLButtonElement): Promise<void> {
  const values = draft(section);
  if (!values) {
    categoryError("Name and slug are required.");
    return;
  }
  button.disabled = true;
  button.textContent = "Creating…";
  categoryError(null);
  const res = await call<unknown>("POST", "/api/v1/categories", values, "Category create failed.");
  button.disabled = false;
  button.textContent = "Add";
  if (!res.ok || !isCategory(res.data)) {
    categoryError(res.ok ? "Category create failed." : res.message);
    return;
  }
  list()?.append(row(res.data));
  sortRows();
  syncOptions(res.data, null);
  for (const name of ["name", "slug"]) {
    const field = input(section, name);
    if (field) field.value = "";
  }
  categoryNotice(`Saved: ${res.data.name}`);
}

export function initCategories(): void {
  for (const rowEl of findAll(document, ".admin-category-row")) {
    const name = input(rowEl, "name");
    if (name) name.dataset.saved = name.value;
    bindRow(rowEl);
  }
  const section = find(document, '[data-section="create-category"]');
  const add = section && find<HTMLButtonElement>(section, '[data-action="create-category"]');
  if (section && add) add.addEventListener("click", () => void create(section, add));
}
