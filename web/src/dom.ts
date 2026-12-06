/** Tiny DOM helpers: no framework, typed elements. */

/**
 * Sent with every API call of our own pages, so usage metrics count them as
 * the `ui` surface (ticket 09; `crates/bookmarks-worker/src/usage`).
 */
export const UI_HEADERS = { "X-Bookmarks-Surface": "ui" } as const;

type Attr = string | number | boolean | null | undefined;
export type Child = Node | string | null | undefined | false;

/**
 * Create an element. `attrs`: `class` and any attribute; `true` sets an
 * empty attribute, `false`/`null`/`undefined` leaves it out.
 */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, Attr> = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [name, value] of Object.entries(attrs)) {
    if (value === false || value === null || value === undefined) continue;
    el.setAttribute(name, value === true ? "" : String(value));
  }
  append(el, children);
  return el;
}

/** Append children, skipping empty ones. */
export function append(el: Element, children: Child[]): void {
  for (const child of children) {
    if (child === null || child === undefined || child === false) continue;
    el.append(child);
  }
}

/** Replace every child of `el`. */
export function replaceChildren(el: Element, ...children: Child[]): void {
  el.replaceChildren();
  append(el, children);
}

/** The first match of `selector` under `root`, or `null`. */
export function find<T extends Element = HTMLElement>(root: ParentNode, selector: string): T | null {
  return root.querySelector<T>(selector);
}

/** Every match of `selector` under `root`. */
export function findAll<T extends Element = HTMLElement>(root: ParentNode, selector: string): T[] {
  return Array.from(root.querySelectorAll<T>(selector));
}

/** Read a JSON response body; `null` when it is not JSON. */
export async function readJson(res: Response): Promise<unknown> {
  try {
    return (await res.json()) as unknown;
  } catch {
    return null;
  }
}

/** True for a plain object. */
export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
