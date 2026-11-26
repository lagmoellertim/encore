/**
 * Runs the frontend unit tests: every `*.test.ts(x)` file under `src/`.
 *
 * A test file is a plain script that throws (usually through `node:assert`) when something is
 * wrong. Each one is loaded through Vite's SSR module loader, so it can import components the same
 * way the app does: JSX, extensionless imports and CSS imports all work.
 */
import { readdirSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const srcDir = path.join(root, 'src');

function findTests(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return findTests(full);
    return /\.test\.tsx?$/.test(entry.name) ? [full] : [];
  });
}

const tests = findTests(srcDir).sort();
const server = await createServer({
  root,
  configFile: path.join(root, 'vite.config.ts'),
  logLevel: 'error',
  appType: 'custom',
  server: { middlewareMode: true, hmr: false, watch: null },
});

let failed = 0;
for (const file of tests) {
  const name = path.relative(root, file);
  try {
    await server.ssrLoadModule(file);
    console.log(`ok    ${name}`);
  } catch (error) {
    failed += 1;
    console.error(`FAIL  ${name}`);
    console.error(error);
  }
}
await server.close();

console.log(`\n${tests.length - failed} passed, ${failed} failed`);
process.exitCode = failed > 0 ? 1 : 0;
