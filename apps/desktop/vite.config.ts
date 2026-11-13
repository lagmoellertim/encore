import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const host = process.env.TAURI_DEV_HOST;

/** One file per screen: src/workbench/pins/<screen>.json. */
const PINS_DIR = fileURLToPath(new URL("./src/workbench/pins", import.meta.url));
const PINS_ROUTE = "/__workbench/pins";
const MAX_PINS_BODY = 1_000_000;
const SCREEN_NAME = /^[a-z0-9-]+$/;

interface Pin {
  id: string;
  label: string;
  scenario: string;
  idea: string;
  knobs: object;
}

/** Shape check for one screen's pins: [{ id, label, scenario, idea, knobs }]. */
function isPinList(value: unknown): value is Pin[] {
  return (
    Array.isArray(value) &&
    value.every(
      (pin) =>
        typeof pin === "object" &&
        pin !== null &&
        typeof pin.id === "string" &&
        typeof pin.label === "string" &&
        typeof pin.scenario === "string" &&
        typeof pin.idea === "string" &&
        typeof pin.knobs === "object" &&
        pin.knobs !== null
    )
  );
}

/** Shape check for the whole body: { "<screen>": [pin] }, with screen names that map to a file. */
function isPinsFile(value: unknown): value is Record<string, Pin[]> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  return Object.entries(value).every(([screen, list]) => SCREEN_NAME.test(screen) && isPinList(list));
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

/** Writes one screen's file to a temporary file and renames it, so a half-written file never lands. */
function writeScreenPins(screen: string, list: Pin[]): void {
  mkdirSync(PINS_DIR, { recursive: true });
  const file = path.join(PINS_DIR, `${screen}.json`);
  const next = JSON.stringify(list, null, 2) + "\n";
  if (existsSync(file) && readFileSync(file, "utf8") === next) return;
  const tmp = `${file}.tmp`;
  writeFileSync(tmp, next);
  renameSync(tmp, file);
}

/**
 * Dev only: the workbench reads and writes src/workbench/pins/<screen>.json through this route, so
 * pins are committed with the prototypes and an agent can read them. The release build has no workbench.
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
        if (req.method !== "POST") {
          res.statusCode = 405;
          res.end();
          return;
        }
        let body = "";
        req.setEncoding("utf8");
        req.on("data", (chunk: string) => {
          body += chunk;
          if (body.length > MAX_PINS_BODY) req.destroy();
        });
        req.on("end", () => {
          let parsed: unknown;
          try {
            parsed = JSON.parse(body);
          } catch {
            res.statusCode = 400;
            res.end("Body is not JSON");
            return;
          }
          if (!isPinsFile(parsed)) {
            res.statusCode = 400;
            res.end("Body is not a pins file");
            return;
          }
          for (const [screen, list] of Object.entries(parsed)) writeScreenPins(screen, list);
          res.setHeader("Content-Type", "application/json");
          res.end('{"ok":true}');
        });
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
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    target: "esnext",
    minify: !process.env.TAURI_ENV_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
