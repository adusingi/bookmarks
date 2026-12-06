/**
 * The browser assets of the Worker's pages (ticket 03): one CSS file
 * (Tailwind + the board styles + the themes) and one small script.
 * Output: web/dist, served by Workers Static Assets
 * (crates/bookmarks-worker/wrangler.jsonc). The entry names are fixed
 * (assets/app.js, assets/app.css) because the Rust templates link them;
 * the static-assets server revalidates them with an ETag.
 */

import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import { buildThemeStyles } from "./src/themes.ts";

const THEMES_ID = "virtual:themes.css";

/** `import "virtual:themes.css"` gives the theme variables of src/themes.ts. */
function themesCss(): Plugin {
  return {
    name: "bookmarks-themes-css",
    resolveId(id) {
      return id === THEMES_ID ? `\0${THEMES_ID}` : undefined;
    },
    load(id) {
      return id === `\0${THEMES_ID}` ? buildThemeStyles() : undefined;
    },
  };
}

export default defineConfig({
  root: fileURLToPath(new URL(".", import.meta.url)),
  publicDir: "public",
  plugins: [tailwindcss(), themesCss()],
  // Tailwind runs as the Vite plugin; do not look for a PostCSS config.
  css: { postcss: {} },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
    // No inlined fonts or images: everything stays a separate file.
    assetsInlineLimit: 0,
    rolldownOptions: {
      input: { app: fileURLToPath(new URL("./src/main.ts", import.meta.url)) },
      output: {
        entryFileNames: "assets/[name].js",
        chunkFileNames: "assets/[name]-[hash].js",
        assetFileNames: (info) =>
          info.names.some((n) => n.endsWith(".css")) ? "assets/app.css" : "assets/[name]-[hash][extname]",
      },
    },
  },
});
