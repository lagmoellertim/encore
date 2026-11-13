// Every prototypes/<screen>/index.tsx registers itself on import, so a new screen touches no shared file.
import.meta.glob('./*/index.tsx', { eager: true });
