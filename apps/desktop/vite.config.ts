import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { readFileSync, renameSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const host = process.env.TAURI_DEV_HOST;

const PINS_FILE = fileURLToPath(new URL("./src/workbench/pins.json", import.meta.url));
const PINS_ROUTE = "/__workbench/pins";
const MAX_PINS_BODY = 1_000_000;

/** Shape check for pins.json: { "<screen>": [{ id, label, scenario, idea, knobs }] }. */
function isPinsFile(value: unknown): boolean {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  return Object.values(value).every(
    (list) =>
      Array.isArray(list) &&
      list.every(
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

/**
 * Dev only: the workbench reads and writes src/workbench/pins.json through this route, so pins are
 * committed with the prototypes and an agent can read them. The release build has no workbench.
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
          res.end(readFileSync(PINS_FILE, "utf8"));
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
          // Write to a temporary file and rename, so a half-written pins.json never reaches the disk.
          const tmp = `${PINS_FILE}.tmp`;
          writeFileSync(tmp, JSON.stringify(parsed, null, 2) + "\n");
          renameSync(tmp, PINS_FILE);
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
