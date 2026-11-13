/**
 * Turns a file path from the library into a URL the webview can load. The app registers the real
 * converter at startup (main.tsx), so design-system components never import services/ or Tauri
 * themselves. Until one is registered, paths pass through unchanged.
 */
type MediaUrlResolver = (filePath?: string | null) => string | undefined;

let resolver: MediaUrlResolver = (filePath) => filePath ?? undefined;

export function setMediaUrlResolver(next: MediaUrlResolver): void {
  resolver = next;
}

export function getMediaUrlSync(filePath?: string | null): string | undefined {
  return resolver(filePath);
}
