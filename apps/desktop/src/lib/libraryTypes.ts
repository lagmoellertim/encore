/*
 * The IPC types the Library View is typed with. The View never imports ipc/ itself (check-view-purity
 * checks every import, type-only ones too), so the types reach it through this module. They are
 * type-only re-exports: no runtime code, no calls.
 */
export type { SongSummary, SongDetail, LibrarySection, ShelfInfo } from '../ipc/bindings';
