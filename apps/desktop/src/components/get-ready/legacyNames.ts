import { namesImport } from '../../services/api';

let imported = false;

/**
 * On first open of Get Ready, read aura_players from localStorage once,
 * import names into Rust names_list, and remove the key.
 */
export async function importLegacyNames(): Promise<void> {
  if (imported) return;
  imported = true;

  try {
    const raw = typeof window !== 'undefined' ? localStorage.getItem('aura_players') : null;
    if (!raw) return;

    let parsed: any;
    try {
      parsed = JSON.parse(raw);
    } catch {
      localStorage.removeItem('aura_players');
      return;
    }

    const names: string[] = [];
    if (Array.isArray(parsed)) {
      for (const item of parsed) {
        if (typeof item === 'string' && item.trim()) {
          names.push(item.trim());
        } else if (item && typeof item.name === 'string' && item.name.trim()) {
          names.push(item.name.trim());
        }
      }
    }

    const uniqueNames = Array.from(new Set(names));
    if (uniqueNames.length > 0) {
      await namesImport(uniqueNames).catch(console.warn);
    }
    localStorage.removeItem('aura_players');
  } catch (err) {
    console.warn('Failed to import legacy names from aura_players:', err);
    try {
      localStorage.removeItem('aura_players');
    } catch {}
  }
}
