// ESLint for the TypeScript that remains after Next.js was removed
// (ticket 03): the browser script (web/), the screenshot and fixture
// scripts, the Postgres tools (db/) and the Telegram bot (agent/, removed
// in ticket 04).
import js from "@eslint/js";
import { defineConfig, globalIgnores } from "eslint/config";
import tseslint from "typescript-eslint";

export default defineConfig([
  globalIgnores([
    "node_modules/**",
    "web/dist/**",
    // Agent worktrees and Rust build output are not part of the TS code.
    ".claude/**",
    "target/**",
    // worker-build output and wrangler state of the Rust Worker.
    "crates/*/build/**",
    "crates/*/.wrangler/**",
  ]),
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    // TypeScript checks names itself (typescript-eslint's advice).
    files: ["**/*.ts", "**/*.mts"],
    rules: { "no-undef": "off" },
  },
]);
