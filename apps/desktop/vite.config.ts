import { defineConfig, type Plugin, type ViteDevServer } from "vite";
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
/** The workbench's album covers, one per song index (s000.jpg, …), downloaded by scripts/fetch-workbench-covers.ts. Gitignored. */
const COVERS_DIR = fileURLToPath(new URL("./.workbench/covers", import.meta.url));
const COVERS_ROUTE = "/__workbench/covers";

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

/** Serves the GET files of one folder under `route`, only those with `extension`, never a path outside the folder. */
function serveFolder(server: ViteDevServer, route: string, dir: string, extension: string, contentType: string): void {
  server.middlewares.use(route, (req, res) => {
    const rel = decodeURIComponent((req.url ?? "/").split("?")[0]).replace(/^\/+/, "");
    const file = path.join(dir, rel);
    if (req.method !== "GET" || !rel.endsWith(extension) || !file.startsWith(dir + path.sep) || !existsSync(file) || !statSync(file).isFile()) {
      res.statusCode = 404;
      res.end();
      return;
    }
    res.setHeader("Content-Type", contentType);
    res.setHeader("Cache-Control", "no-store");
    res.end(readFileSync(file));
  });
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
      serveFolder(server, THUMBS_ROUTE, THUMBS_DIR, ".webp", "image/webp");
      serveFolder(server, COVERS_ROUTE, COVERS_DIR, ".jpg", "image/jpeg");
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
