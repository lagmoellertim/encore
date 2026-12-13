#!/usr/bin/env node

/**
 * Encore Flatpak Build Script
 * Packages the Linux release binary into a standalone `.flatpak` bundle.
 * Requires `flatpak` and `flatpak-builder` on Linux.
 */

import { execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

function hasBinary(cmd: string): boolean {
  try {
    const checkCmd = process.platform === 'win32' ? `where ${cmd}` : `command -v ${cmd}`;
    execSync(checkCmd, { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

function main() {
  if (process.platform !== 'linux') {
    console.error('Flatpak packaging is only supported on Linux.');
    console.error(
      'For CI builds, the GitHub Actions workflow (.github/workflows/artifacts.yml) builds Flatpaks automatically.'
    );
    process.exit(1);
  }

  if (!hasBinary('flatpak') || !hasBinary('flatpak-builder')) {
    console.error('Error: "flatpak" and "flatpak-builder" are required to build Flatpak packages.');
    console.error('Install them using your package manager:');
    console.error('  Ubuntu/Debian: sudo apt install flatpak flatpak-builder');
    console.error('  Fedora:        sudo dnf install flatpak flatpak-builder');
    console.error('  Arch:          sudo pacman -S flatpak flatpak-builder');
    process.exit(1);
  }

  const rootDir = process.cwd();
  const packagingDir = path.join(rootDir, 'packaging', 'flatpak');
  const releaseBin = path.join(rootDir, 'target', 'release', 'encore');
  const iconsDir = path.join(rootDir, 'apps/desktop/src-tauri/icons');

  // 1. Ensure release binary exists
  if (!fs.existsSync(releaseBin)) {
    console.log('===> [1/4] Building release binary...');
    execSync('just build-frontend', { stdio: 'inherit' });
    execSync('cargo build --release --bin encore', { stdio: 'inherit' });
  } else {
    console.log('===> [1/4] Release binary found at target/release/encore');
  }

  // 2. Stage files in packaging/flatpak/
  console.log('===> [2/4] Staging files for Flatpak packaging...');
  fs.copyFileSync(releaseBin, path.join(packagingDir, 'encore'));
  fs.chmodSync(path.join(packagingDir, 'encore'), 0o755);

  const ffmpegBin = execSync('which ffmpeg', { encoding: 'utf8' }).trim();
  fs.copyFileSync(ffmpegBin, path.join(packagingDir, 'ffmpeg'));
  fs.chmodSync(path.join(packagingDir, 'ffmpeg'), 0o755);

  // A local bundle takes uv from PATH; release builds bundle a pinned one (artifacts.yml).
  const uvBin = execSync('which uv', { encoding: 'utf8' }).trim();
  fs.copyFileSync(uvBin, path.join(packagingDir, 'uv'));
  fs.chmodSync(path.join(packagingDir, 'uv'), 0o755);

  // Dawn for WebGPU (vocal splitting on the graphics card), when the build has it (x86_64).
  const libDir = path.join(packagingDir, 'lib');
  fs.mkdirSync(libDir, { recursive: true });
  const dawn = path.join(rootDir, 'target', 'release', 'libwebgpu_dawn.so');
  if (fs.existsSync(dawn)) {
    fs.copyFileSync(dawn, path.join(libDir, 'libwebgpu_dawn.so'));
    fs.chmodSync(path.join(libDir, 'libwebgpu_dawn.so'), 0o755);
  }

  // The manifest installs each tool's license; CI copies the real ones. A local build
  // without them gets a pointer to the upstream license instead.
  const licenses: Record<string, string> = {
    'LICENSE.ffmpeg.txt': 'https://github.com/FFmpeg/FFmpeg/blob/master/LICENSE.md',
    'LICENSE.uv.txt': 'https://github.com/astral-sh/uv/blob/main/LICENSE-MIT',
  };
  for (const [file, url] of Object.entries(licenses)) {
    const staged = path.join(packagingDir, file);
    if (!fs.existsSync(staged)) fs.writeFileSync(staged, `License: ${url}\n`);
  }

  fs.copyFileSync(path.join(iconsDir, '128x128.png'), path.join(packagingDir, 'icon_128.png'));
  fs.copyFileSync(path.join(iconsDir, 'icon.png'), path.join(packagingDir, 'icon_512.png'));
  fs.copyFileSync(path.join(iconsDir, 'icon.svg'), path.join(packagingDir, 'icon.svg'));

  // 3. Build Flatpak with flatpak-builder
  console.log('===> [3/4] Running flatpak-builder...');
  const repoDir = path.join(packagingDir, 'repo');
  const buildDir = path.join(packagingDir, 'build-dir');
  const manifest = path.join(packagingDir, 'de.lagmoellertim.encore.yml');

  // The manifest's --device-if needs Flatpak 1.17+: Flathub's builder brings one, an older
  // distribution flatpak-builder refuses the manifest.
  let builder = 'flatpak-builder';
  try {
    execSync('flatpak info org.flatpak.Builder', { stdio: 'ignore' });
    builder = 'flatpak run org.flatpak.Builder';
  } catch {
    console.log('     org.flatpak.Builder is not installed; using flatpak-builder (needs Flatpak 1.17+).');
    console.log('     flatpak install flathub org.flatpak.Builder');
  }
  execSync(`${builder} --force-clean --repo="${repoDir}" "${buildDir}" "${manifest}"`, {
    stdio: 'inherit',
    cwd: packagingDir,
  });

  // 4. Create standalone .flatpak bundle
  console.log('===> [4/4] Creating single-file Flatpak bundle...');
  const bundlePath = path.join(rootDir, 'Encore.flatpak');
  execSync(
    `flatpak build-bundle "${repoDir}" "${bundlePath}" de.lagmoellertim.encore --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo`,
    { stdio: 'inherit' }
  );

  console.log(`\n===> Flatpak bundle successfully created at ${bundlePath}`);
  console.log('===> To test install locally:');
  console.log(`     flatpak install --user --bundle "${bundlePath}"`);
}

try {
  main();
} catch (err) {
  console.error('Flatpak build failed:', err);
  process.exit(1);
}
