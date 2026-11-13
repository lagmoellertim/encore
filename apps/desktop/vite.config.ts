import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const host = process.env.TAURI_DEV_HOST;

/** One file per screen: src/workbench/pins/<screen>.json. Agents edit these by hand; the workbench only reads them. */
const PINS_DIR = fileURLToPath(new URL("./src/workbench/pins", import.meta.url));
const PINS_ROUTE = "/__workbench/pins";
/** Stills of the pinned frames, written by pnpm capture --workbench (one 480 px WebP per pin). Gitignored. */
const THUMBS_DIR = fileURLToPath(new URL("./.workbench/thumbs", import.meta.url));
const THUMBS_ROUTE = "/__workbench/thumbs";

interface Pin {
  id: string;
  label: string;
  scenario: string;
  idea: string;
  knobs: object;
}

/** Reads every screen's file into one object, so the client sees the same shape as before. */
function readAllPins(): Record<string, Pin[]> {
  if (!existsSync(PINS_DIR)) return {};
  const out: Record<string, Pin[]> = {};
  for (const file of readdirSync(PINS_DIR).sort()) {
    if (!file.endsWith(".json")) continue;
    const screen = file.slice(0, -".json".length);
    out[screen] = JSON.parse(readFileSync(path.join(PINS_DIR, file), "utf8")) as Pin[];
  }
  return out;
}

/**
 * Dev only: the workbench reads src/workbench/pins/<screen>.json through this route, and the stills in .workbench/thumbs. Pins are committed with
 * the prototypes and written by hand (or by an agent), never by the workbench. The release build has no workbench.
 */
function workbenchPins(): Plugin {
  return {
    name: "aura-workbench-pins",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use(PINS_ROUTE, (req, res) => {
        if (req.method === "GET") {
          res.setHeader("Content-Type", "application/json");
          res.setHeader("Cache-Control", "no-store");
          res.end(JSON.stringify(readAllPins()));
          return;
        }
        res.statusCode = 405;
        res.end();
      });
      server.middlewares.use(THUMBS_ROUTE, (req, res) => {
        const rel = decodeURIComponent((req.url ?? "/").split("?")[0]).replace(/^\/+/, "");
        const file = path.join(THUMBS_DIR, rel);
        if (req.method !== "GET" || !rel.endsWith(".webp") || !file.startsWith(THUMBS_DIR + path.sep) || !existsSync(file) || !statSync(file).isFile()) {
          res.statusCode = 404;
          res.end();
          return;
        }
        res.setHeader("Content-Type", "image/webp");
        res.setHeader("Cache-Control", "no-store");
        res.end(readFileSync(file));
      });
    },
  };
}

export default defineConfig({
  plugins: [react(), workbenchPins()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 5174,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**", "**/.workbench/**"],
    },
  },
  build: {
    target: "esnext",
    minify: !process.env.TAURI_ENV_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
