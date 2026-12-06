/**
 * `/api/v1` calls of the admin, as the signed-in owner: the session cookie
 * (same origin) and the session's CSRF token from `<meta name="csrf-token">`
 * in `X-CSRF-Token`. A 401 (session gone) goes to the sign-in page.
 */

import { UI_HEADERS, find, isRecord, readJson } from "../dom";

export type Result<T> = { ok: true; data: T } | { ok: false; message: string };

function csrfToken(): string {
  return find<HTMLMetaElement>(document, 'meta[name="csrf-token"]')?.content ?? "";
}

/** The envelope's error message, or `fallback`. */
function errorMessage(body: unknown, fallback: string): string {
  if (isRecord(body) && isRecord(body.error) && typeof body.error.message === "string") {
    return body.error.message;
  }
  return fallback;
}

export async function call<T>(
  method: "POST" | "PATCH" | "DELETE",
  path: string,
  body: unknown,
  fallback: string,
): Promise<Result<T>> {
  let res: Response;
  try {
    res = await fetch(path, {
      method,
      credentials: "same-origin",
      headers: {
        "Content-Type": "application/json",
        "X-CSRF-Token": csrfToken(),
        ...UI_HEADERS,
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    return { ok: false, message: fallback };
  }
  const json = await readJson(res);
  if (res.status === 401) {
    window.location.href = "/login?next=%2Fadmin";
    return { ok: false, message: fallback };
  }
  if (!res.ok || !isRecord(json) || json.success !== true) {
    return { ok: false, message: errorMessage(json, fallback) };
  }
  return { ok: true, data: json.data as T };
}

export type Category = { id: number; name: string; slug: string };

export function isCategory(value: unknown): value is Category {
  return (
    isRecord(value) && typeof value.id === "number" && typeof value.name === "string" && typeof value.slug === "string"
  );
}
