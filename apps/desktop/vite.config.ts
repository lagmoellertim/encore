import { defineConfig, type Plugin, type ViteDevServer } from "vite";
import react from "@vitejs/plugin-react";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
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
/** One-frame song-video stills for the Sing frames, made by scripts/still-workbench-videos.ts. Gitignored. */
const VIDEOS_DIR = fileURLToPath(new URL("./.workbench/videos", import.meta.url));
const VIDEOS_ROUTE = "/__workbench/videos";
/**
 * The workbench's pages and the frames on them, like a design canvas file: committed, written by the workbench on every change, and
 * editable by hand or by an agent. An edit from outside reaches open workbenches live.
 */
const BOARD_FILE = fileURLToPath(new URL("./src/workbench/board.json", import.meta.url));
const BOARD_ROUTE = "/__workbench/board";
const BOARD_EVENT = "workbench:board";
const BOARD_MAX_BYTES = 8 * 1024 * 1024;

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
    res.setHeader("Accept-Ranges", "bytes");
    const body = readFileSync(file);
    // A video seeks with Range requests; without a 206 answer the browser can't jump to a position.
    const range = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range ?? "");
    if (range && (range[1] || range[2])) {
      const start = range[1] ? Number(range[1]) : Math.max(0, body.length - Number(range[2]));
      const end = range[1] && range[2] ? Math.min(Number(range[2]), body.length - 1) : body.length - 1;
      if (start > end || start >= body.length) {
        res.statusCode = 416;
        res.setHeader("Content-Range", `bytes */${body.length}`);
        res.end();
        return;
      }
      res.statusCode = 206;
      res.setHeader("Content-Range", `bytes ${start}-${end}/${body.length}`);
      res.end(body.subarray(start, end + 1));
      return;
    }
    res.end(body);
  });
}

/**
 * GET reads src/workbench/board.json (404 while there is none), PUT replaces it. When the file changes on disk and the change is not the
 * workbench's own last write, every open workbench gets the new pages.
 */
function workbenchBoard(server: ViteDevServer): void {
  let lastWritten = existsSync(BOARD_FILE) ? readFileSync(BOARD_FILE, "utf8") : "";
  server.middlewares.use(BOARD_ROUTE, (req, res) => {
    res.setHeader("Cache-Control", "no-store");
    if (req.method === "GET") {
      if (!existsSync(BOARD_FILE)) {
        res.statusCode = 404;
        res.end();
        return;
      }
      res.setHeader("Content-Type", "application/json");
      res.end(readFileSync(BOARD_FILE));
      return;
    }
    if (req.method !== "PUT") {
      res.statusCode = 405;
      res.end();
      return;
    }
    const chunks: Buffer[] = [];
    let size = 0;
    req.on("data", (chunk: Buffer) => {
      size += chunk.length;
      if (size <= BOARD_MAX_BYTES) chunks.push(chunk);
    });
    req.on("end", () => {
      try {
        if (size > BOARD_MAX_BYTES) throw new Error("too large");
        const parsed = JSON.parse(Buffer.concat(chunks).toString("utf8"));
        if (!parsed || !Array.isArray(parsed.pages)) throw new Error("no pages");
        const text = JSON.stringify({ v: 1, pages: parsed.pages }, null, 2) + "\n";
        if (text !== lastWritten) {
          lastWritten = text;
          writeFileSync(BOARD_FILE, text);
        }
        res.statusCode = 204;
        res.end();
      } catch {
        res.statusCode = 400;
        res.end();
      }
    });
  });
  const onDisk = (file: string) => {
    if (path.resolve(file) !== BOARD_FILE) return;
    try {
      const text = readFileSync(BOARD_FILE, "utf8");
      if (text === lastWritten) return;
      const parsed = JSON.parse(text);
      if (!parsed || !Array.isArray(parsed.pages)) return;
      lastWritten = text;
      server.ws.send({ type: "custom", event: BOARD_EVENT, data: { pages: parsed.pages } });
    } catch {
      // A half-written file: the next change event brings the whole one.
    }
  };
  server.watcher.add(BOARD_FILE);
  server.watcher.on("add", onDisk);
  server.watcher.on("change", onDisk);
}

/**
 * Dev only: the workbench reads src/workbench/pins/<screen>.json through this route, and the stills in .workbench/thumbs. Pins are committed with
 * the prototypes and written by hand (or by an agent), never by the workbench. The release build has no workbench.
 */
function workbenchPins(): Plugin {
  return {
    name: "encore-workbench-pins",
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
      workbenchBoard(server);
      serveFolder(server, THUMBS_ROUTE, THUMBS_DIR, ".webp", "image/webp");
      serveFolder(server, COVERS_ROUTE, COVERS_DIR, ".jpg", "image/jpeg");
      serveFolder(server, VIDEOS_ROUTE, VIDEOS_DIR, ".mp4", "video/mp4");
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
    // The app loads its bundle from disk, not over a network, so one large chunk costs nothing.
    chunkSizeWarningLimit: 1024,
  },
});
