/*
 * The screens whose rows the overview hides (Screens ▾ in the top bar). Remembered per browser; a hidden row isn't
 * laid out or mounted. Storage may be unavailable; then every row shows.
 */

const STORAGE_KEY = 'workbench.hiddenScreens';

export function rememberedHidden(): string[] {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(parsed) ? parsed.filter((id): id is string => typeof id === 'string') : [];
  } catch {
    return [];
  }
}

export function rememberHidden(ids: string[]): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(ids));
  } catch {
    // Not remembered; the rows still hide for this page.
  }
}
