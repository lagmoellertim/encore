import { execSync, spawnSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import * as readline from 'node:readline';

interface ToolCheck {
  name: string;
  ok: boolean;
  version?: string;
  error?: string;
}

function checkNode(): ToolCheck {
  const version = process.versions.node;
  const [major, minor] = version.split('.').map((n) => parseInt(n, 10));
  if (major > 23 || (major === 23 && minor >= 6)) {
    return { name: 'Node.js', ok: true, version: `v${version}` };
  }
  return {
    name: 'Node.js',
    ok: false,
    version: `v${version}`,
    error: `Node >= 23.6 required (found v${version}). Please update Node.js.`,
  };
}

function checkCmd(name: string, cmd: string, args: string[]): ToolCheck {
  try {
    const res = spawnSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
    if (res.status === 0) {
      const firstLine = (res.stdout || '').trim().split('\n')[0];
      return { name, ok: true, version: firstLine };
    }
    return { name, ok: false, error: res.stderr?.trim() || `Exit code ${res.status}` };
  } catch (err: any) {
    return { name, ok: false, error: err.message };
  }
}

async function promptUser(question: string): Promise<boolean> {
  if (!process.stdin.isTTY || !process.stdout.isTTY || process.argv.includes('--no-prompt')) {
    return false;
  }
  const rl = readline.createInterface({
    input: process.stdin,
    output: process.stdout,
  });
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      rl.close();
      console.log(' (timed out, skipping)');
      resolve(false);
    }, 5000);

    rl.question(`${question} [Y/n] `, (answer) => {
      clearTimeout(timer);
      rl.close();
      const trimmed = answer.trim().toLowerCase();
      resolve(trimmed === '' || trimmed === 'y' || trimmed === 'yes');
    });
  });
}

async function configureCargoSccache(): Promise<void> {
  const homeDir = os.homedir();
  const cargoDir = path.join(homeDir, '.cargo');
  const configPath = path.join(cargoDir, 'config.toml');

  let existing = '';
  if (fs.existsSync(configPath)) {
    existing = fs.readFileSync(configPath, 'utf8');
  }

  if (existing.includes('rustc-wrapper') && existing.includes('sccache')) {
    console.log('✓ User ~/.cargo/config.toml already has sccache configured.');
    return;
  }

  const shouldConfigure =
    process.argv.includes('--configure-cargo') ||
    process.argv.includes('-y') ||
    process.argv.includes('--yes') ||
    (await promptUser('Would you like to configure rustc-wrapper = "sccache" in ~/.cargo/config.toml?'));

  if (shouldConfigure) {
    try {
      fs.mkdirSync(cargoDir, { recursive: true });
      let newContent = existing;
      if (!newContent.includes('[build]')) {
        newContent += '\n[build]\nrustc-wrapper = "sccache"\n';
      } else {
        newContent = newContent.replace('[build]', '[build]\nrustc-wrapper = "sccache"');
      }
      fs.writeFileSync(configPath, newContent, 'utf8');
      console.log(`✓ Added rustc-wrapper = "sccache" to ${configPath}`);
    } catch (e: any) {
      console.warn(`! Could not update ${configPath}: ${e.message}`);
    }
  } else {
    console.log('ℹ Tip: To enable sccache for manual cargo runs, add to ~/.cargo/config.toml:');
    console.log('  [build]\n  rustc-wrapper = "sccache"');
  }
}

async function main() {
  console.log('===> [Worktree Setup] Checking required tools...');

  const nodeCheck = checkNode();
  const cargoCheck = checkCmd('Cargo', 'cargo', ['--version']);
  const rustcCheck = checkCmd('Rustc', 'rustc', ['--version']);
  const pnpmCheck = checkCmd('pnpm', 'pnpm', ['--version']);
  const sccacheCheck = checkCmd('sccache', 'sccache', ['--version']);

  const checks = [nodeCheck, cargoCheck, rustcCheck, pnpmCheck, sccacheCheck];

  for (const c of checks) {
    if (c.ok) {
      console.log(`  ✓ ${c.name}: ${c.version}`);
    } else {
      console.log(`  ✗ ${c.name}: ${c.error || 'not found'}`);
    }
  }

  if (!nodeCheck.ok || !cargoCheck.ok || !rustcCheck.ok || !pnpmCheck.ok) {
    console.error('\nERROR: Missing required development tools. Please install them and re-run setup.');
    process.exit(1);
  }

  if (sccacheCheck.ok) {
    await configureCargoSccache();

    // Ensure sccache server is active with 30GB cache limit
    process.env.SCCACHE_CACHE_SIZE = process.env.SCCACHE_CACHE_SIZE || '30G';
    try {
      execSync('sccache --start-server', { stdio: 'ignore' });
    } catch {}
  } else {
    console.warn('\n! Warning: sccache is not installed. Shared build caching across worktrees will be inactive.');
    console.warn('  Install via: brew install sccache (macOS) or cargo install sccache');
  }

  console.log('\n===> [Worktree Setup] Installing node dependencies via pnpm...');
  try {
    execSync('pnpm install --frozen-lockfile --prefer-offline', {
      stdio: 'inherit',
    });
  } catch (err: any) {
    console.warn('! Frozen lockfile install failed; retrying with pnpm install --prefer-offline...');
    execSync('pnpm install --prefer-offline', {
      stdio: 'inherit',
    });
  }

  // The Rust crate can't compile without the built frontend, so a fresh worktree needs it before cargo test.
  console.log('\n===> [Worktree Setup] Building the frontend...');
  execSync('pnpm --filter encore-desktop build', { stdio: 'inherit' });

  if (sccacheCheck.ok) {
    console.log('\n===> [Worktree Setup] Current sccache statistics:');
    try {
      const stats = execSync('sccache --show-stats', { encoding: 'utf8' });
      console.log(stats.trim());
    } catch (e: any) {
      console.warn(`! Could not query sccache stats: ${e.message}`);
    }
  }

  console.log('\n===> [Worktree Setup] Worktree setup complete and ready!');
}

main().catch((err) => {
  console.error(`\nERROR during worktree setup: ${err.message}`);
  process.exit(1);
});
