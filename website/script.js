// Download links point at the release's version-less file names, so they never go stale.
const REPO = 'lagmoellertim/encore';
const LATEST = `https://github.com/${REPO}/releases/latest/download/`;

for (const a of document.querySelectorAll('[data-file]')) a.href = LATEST + a.dataset.file;

// The big button offers the one download that suits the visitor's system.
// Safari and Firefox say "Intel Mac" on every Mac. The graphics chip tells them apart where the browser names it:
// "Apple M1" on Apple Silicon, Intel or AMD on an Intel Mac. Safari only says "Apple GPU", so it gets the universal one.
function macChip() {
  try {
    const gl = document.createElement('canvas').getContext('webgl');
    const info = gl?.getExtension('WEBGL_debug_renderer_info');
    const name = (info && gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) || '';
    if (/Apple M\d/i.test(name)) return 'arm';
    if (/Intel|AMD|Radeon|NVIDIA/i.test(name)) return 'intel';
  } catch {
    // No WebGL: no guess.
  }
  return '';
}

async function detect() {
  const ua = navigator.userAgent;
  const platform = navigator.userAgentData?.platform || navigator.platform || '';
  let arch = '';
  try {
    arch = (await navigator.userAgentData?.getHighEntropyValues(['architecture']))?.architecture || '';
  } catch {
    // Not offered, or refused: the user agent decides.
  }
  // Phones, tablets and Chromebooks get no guess. An iPad's Safari says it is a Mac; only its touch screen gives it away.
  if (
    /iPhone|iPad|Android|CrOS|Chrome OS/i.test(ua + platform) ||
    (/Mac/i.test(platform) && navigator.maxTouchPoints > 1)
  )
    return null;
  if (/Mac/i.test(platform)) {
    const chip = arch === 'arm' ? 'arm' : arch === 'x86' ? 'intel' : macChip();
    if (chip === 'arm') return { os: 'mac', file: 'encore-macos-arm64.dmg', sub: 'for Mac with Apple Silicon' };
    if (chip === 'intel') return { os: 'mac', file: 'encore-macos-x64.dmg', sub: 'for Mac with Intel' };
    return { os: 'mac', file: 'encore-macos-universal.dmg', sub: 'for Mac' };
  }
  if (/Win/i.test(platform)) {
    const arm = arch === 'arm' || /ARM64/i.test(ua);
    return arm
      ? { os: 'win', file: 'encore-windows-arm64-setup.exe', sub: 'for Windows on ARM' }
      : { os: 'win', file: 'encore-windows-x64-setup.exe', sub: 'for Windows' };
  }
  if (/Linux|X11/i.test(platform + ua)) {
    const arm = arch === 'arm' || /aarch64|arm64/i.test(ua);
    return {
      os: 'linux',
      file: `encore-linux-${arm ? 'aarch64' : 'x86_64'}.AppImage`,
      sub: arm ? 'for Linux on ARM' : 'for Linux',
    };
  }
  return null;
}

detect().then((hit) => {
  if (!hit) return;
  document.getElementById('primary-download').href = LATEST + hit.file;
  document.getElementById('primary-sub').textContent = hit.sub;
  document.querySelector(`.system[data-os="${hit.os}"]`)?.classList.add('is-yours');
});

// The newest release's version, at the end of the line so nothing before it moves. The last one seen is kept, so a
// reload shows it at once; it fades in only the first time, or when it changes.
const versionEl = document.getElementById('version');
function showVersion(text) {
  if (versionEl.textContent === text) return;
  versionEl.textContent = text;
  versionEl.classList.add('is-on');
}
const seen = localStorage.getItem('encore-version-2');
if (seen) {
  versionEl.textContent = seen;
  versionEl.classList.add('is-on', 'is-instant');
}
// version.json sits next to the page and is written when the site is published with a release: same site, no rate
// limit. Without it, GitHub's API answers instead (60 requests an hour for each visitor's address).
const versionText = (version, date) =>
  `Version ${version}, ${new Date(date).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' })}`;
fetch('version.json', { cache: 'no-cache' })
  .then((r) => (r.ok ? r.json() : Promise.reject()))
  .then((v) => versionText(v.version, v.date))
  .catch(() =>
    fetch(`https://api.github.com/repos/${REPO}/releases/latest`)
      .then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((rel) => versionText(rel.tag_name.replace(/^v/, ''), rel.published_at))
  )
  .then((text) => {
    localStorage.setItem('encore-version-2', text);
    showVersion(text);
  })
  .catch(() => {});

// Copy buttons carry their command; where the clipboard is refused, the command is shown to copy by hand.
for (const btn of document.querySelectorAll('[data-copy]')) {
  const label = btn.querySelector('span');
  btn.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(btn.dataset.copy);
      label.textContent = 'Copied';
      setTimeout(() => (label.textContent = 'Copy command'), 1600);
    } catch {
      prompt('Copy this command:', btn.dataset.copy);
    }
  });
}
