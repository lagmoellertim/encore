import { useEffect, useMemo, useRef, useState } from 'react';
import { HintBar, Icon, Overlay, cx, type Hint, type IconName } from '../../design-system/encore';
import { useAction } from '../../input';
import {
  ERROR_TEXT,
  baseName,
  collapseCrumbs,
  crumbs,
  defaultEmptyText,
  entryIsUsable,
  formatFree,
  formatItems,
  formatSize,
  isPlaceRoot,
  joinPath,
  parentOf,
  placeOf,
  usedShare,
  type PathSeparator,
  type PickerEntry,
  type PickerListing,
  type PickerPick,
  type PickerPlace,
} from './filePickerModel';
import './file-picker.css';

/* The file picker (doc-39): a sheet over the screen that opened it. Places and drives on the left, the open folder
 * on the right, the hint bar at the sheet's bottom. Drawn from props; the caller lists folders and picks. */

export interface FilePickerViewProps {
  title: string;
  lead?: string;
  pick: PickerPick;
  extensions?: string[];
  chooseLabel?: string;
  emptyText?: string;
  places: PickerPlace[];
  path: string;
  listing: PickerListing | 'loading';
  pathSeparator: PathSeparator;
  onOpen: (path: string) => void;
  onPick: (path: string) => void;
  onCancel: () => void;
}

const SCOPE = 'file-picker';
const LOADING_DELAY_MS = 300;

const PLACE_ICON: Record<PickerPlace['kind'], IconName> = {
  home: 'folder',
  music: 'speaker',
  downloads: 'download',
  system: 'drive',
  drive: 'drive',
};

const SECTIONS = [
  { id: 'places', label: 'Places', has: (p: PickerPlace) => p.kind !== 'system' && p.kind !== 'drive' },
  { id: 'drives', label: 'Drives', has: (p: PickerPlace) => p.kind === 'system' || p.kind === 'drive' },
];

interface Row {
  entry: PickerEntry;
  usable: boolean;
}

export function FilePickerView({
  title,
  lead,
  pick,
  extensions,
  chooseLabel,
  emptyText,
  places,
  path,
  listing,
  pathSeparator: sep,
  onOpen,
  onPick,
  onCancel,
}: FilePickerViewProps) {
  const [zone, setZone] = useState<'places' | 'list'>('list');
  /** The focused row's name, per folder, while the picker is open. */
  const [memory, setMemory] = useState<Record<string, string>>({});
  const [placeIdx, setPlaceIdx] = useState(0);
  const [slow, setSlow] = useState(false);
  const scrollFocus = useRef(false);
  const rootRef = useRef<HTMLDivElement>(null);

  const place = placeOf(path, places, sep);
  const folderMode = pick === 'folder';
  const loading = listing === 'loading';

  useEffect(() => {
    setSlow(false);
    if (!loading) return;
    const t = setTimeout(() => setSlow(true), LOADING_DELAY_MS);
    return () => clearTimeout(t);
  }, [loading, path]);

  const rows: Row[] = useMemo(
    () =>
      loading || 'error' in listing
        ? []
        : listing.entries.map((entry) => ({ entry, usable: entryIsUsable(entry, pick, extensions) })),
    [listing, loading, pick, extensions]
  );
  const usable = rows.flatMap((r, i) => (r.usable ? [i] : []));
  const remembered = rows.findIndex((r) => r.usable && r.entry.name === memory[path]);
  const row = remembered >= 0 ? remembered : (usable[0] ?? -1);
  const current: Row | undefined = rows[row];
  const focusRow = (i: number, scroll: boolean) => {
    scrollFocus.current = scroll;
    setMemory((m) => ({ ...m, [path]: rows[i].entry.name }));
  };

  // The place the open folder is in is where the places column starts.
  useEffect(() => {
    const at = places.findIndex((p) => p.id === place?.id);
    if (at >= 0) setPlaceIdx(at);
  }, [place?.id, places]);

  // Keep the focused row or place in view when keys moved it (not when the pointer did).
  useEffect(() => {
    if (!scrollFocus.current) return;
    scrollFocus.current = false;
    rootRef.current?.querySelector('[data-focus]')?.scrollIntoView({ block: 'nearest' });
  });

  const up = () => {
    const parent = parentOf(path, sep);
    if (!parent) return;
    setMemory((m) => ({ ...m, [parent]: baseName(path, sep) }));
    setZone('list');
    onOpen(parent);
  };
  const onBack = () => {
    if (isPlaceRoot(path, places) || !parentOf(path, sep)) onCancel();
    else up();
  };
  const activate = (r: Row | undefined) => {
    if (!r || !r.usable) return;
    const to = joinPath(path, r.entry.name, sep);
    if (r.entry.kind === 'folder') {
      setZone('list');
      onOpen(to);
    } else onPick(to);
  };
  const openPlace = (i: number) => {
    setZone('list');
    onOpen(places[i].path);
  };

  useAction(
    'move',
    (dir) => {
      scrollFocus.current = true;
      if (zone === 'places') {
        if (dir === 'up') setPlaceIdx((i) => Math.max(0, i - 1));
        else if (dir === 'down') setPlaceIdx((i) => Math.min(places.length - 1, i + 1));
        else if (dir === 'right') setZone('list');
        return;
      }
      const at = usable.indexOf(row);
      if (dir === 'up' && at > 0) focusRow(usable[at - 1], true);
      else if (dir === 'down' && at >= 0 && at < usable.length - 1) focusRow(usable[at + 1], true);
      else if (dir === 'left') setZone('places');
    },
    { scope: SCOPE }
  );
  useAction('confirm', () => (zone === 'places' ? openPlace(placeIdx) : activate(current)), { scope: SCOPE });
  useAction('secondary', () => onPick(path), { scope: SCOPE, enabled: folderMode });
  useAction('prev', up, { scope: SCOPE });

  const confirmLabel =
    zone === 'places' ? 'Open' : !current ? null : current.entry.kind === 'folder' ? 'Open' : (chooseLabel ?? 'Choose');
  const hints: Hint[] = [
    ...(confirmLabel
      ? [
          {
            action: 'confirm' as const,
            label: confirmLabel,
            onClick: () => (zone === 'places' ? openPlace(placeIdx) : activate(current)),
          },
        ]
      : []),
    ...(folderMode ? [{ action: 'secondary' as const, label: 'Use this folder', onClick: () => onPick(path) }] : []),
    { action: 'prev', label: 'Up a folder', onClick: up },
    { action: 'back', label: 'Back', onClick: onBack },
  ];

  const fullTrail = crumbs(path, place, sep);
  const crumbsRef = useRef<HTMLDivElement>(null);
  const [crumbsWidth, setCrumbsWidth] = useState(0);
  useEffect(() => {
    const el = crumbsRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setCrumbsWidth(el.clientWidth));
    ro.observe(el);
    setCrumbsWidth(el.clientWidth);
    return () => ro.disconnect();
  }, []);
  const trail = useMemo(() => {
    const el = crumbsRef.current;
    if (!el || crumbsWidth === 0) return fullTrail;
    const style = getComputedStyle(el);
    const ctx = document.createElement('canvas').getContext('2d');
    if (!ctx) return fullTrail;
    ctx.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
    // Each crumb after the first adds the gap, the separator and its margins (6 + ~12 + 10 px, with a little slack).
    const widthOf = (items: string[]) =>
      items.reduce((w, c, i) => w + ctx.measureText(c).width + (i > 0 ? 32 : 0), 0);
    return collapseCrumbs(fullTrail, (items) => widthOf(items) <= crumbsWidth);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fullTrail.join('\u0000'), crumbsWidth]);
  const failed = !loading && 'error' in listing;
  const nothing = !loading && !failed && usable.length === 0;

  return (
    <Overlay title={title} scope={SCOPE} onClose={onBack} closeOnBackdrop={false}>
      <div className="fp-sheet" role="document" ref={rootRef}>
        <header>
          <h2>{title}</h2>
          {lead ? <p>{lead}</p> : null}
        </header>
        <div className="fp">
          <nav className="fp-places" aria-label="Places and drives">
            {SECTIONS.map((sec) => {
              const inSec = places.map((p, i) => ({ p, i })).filter(({ p }) => sec.has(p));
              if (inSec.length === 0) return null;
              return (
                <div key={sec.id} className="fp-section" role="group" aria-label={sec.label}>
                  <h3 className="fp-section-label">{sec.label}</h3>
                  {inSec.map(({ p, i }) => {
                    const focused = zone === 'places' && i === placeIdx;
                    return (
                      <button
                        key={p.id}
                        type="button"
                        className={cx(
                          'enck-nav-item fp-place',
                          p.space && 'has-space',
                          focused && 'is-focus',
                          place?.id === p.id && 'is-here'
                        )}
                        {...(focused ? { 'data-focus': '' } : {})}
                        onMouseEnter={() => {
                          setZone('places');
                          setPlaceIdx(i);
                        }}
                        onClick={() => openPlace(i)}
                      >
                        <Icon name={PLACE_ICON[p.kind]} size={24} />
                        <span className="fp-place-label">
                          <span className="fp-place-line">
                            <span className="fp-place-name">{p.label}</span>
                            {p.space ? <small>{formatFree(p.space.free)}</small> : null}
                          </span>
                          {p.space ? (
                            <span
                              className="fp-usage"
                              role="meter"
                              aria-valuemin={0}
                              aria-valuemax={p.space.total}
                              aria-valuenow={p.space.total - p.space.free}
                              aria-label={`${p.label} usage`}
                            >
                              <span className="fp-usage-fill" style={{ width: `${usedShare(p.space) * 100}%` }} />
                            </span>
                          ) : null}
                        </span>
                      </button>
                    );
                  })}
                </div>
              );
            })}
          </nav>
          <section className="fp-folder" aria-label={fullTrail.join(' › ')}>
            <div className="fp-crumbs" ref={crumbsRef}>
              {trail.map((c, i) => (
                <span key={i} className={cx(i === trail.length - 1 && 'is-last')}>
                  {i > 0 ? <span className="fp-sep">›</span> : null}
                  <span className="fp-crumb-text">{c}</span>
                </span>
              ))}
            </div>
            <div className="fp-list" role="listbox" aria-label={title}>
              {rows.map((r, i) => {
                const focused = zone === 'list' && i === row;
                const e = r.entry;
                return (
                  <button
                    key={e.name}
                    type="button"
                    className={cx('enck-row fp-row', focused && 'is-focus', !r.usable && 'is-dimmed')}
                    {...(focused ? { 'data-focus': '' } : {})}
                    aria-disabled={!r.usable || undefined}
                    onMouseEnter={() => {
                      if (!r.usable) return;
                      setZone('list');
                      focusRow(i, false);
                    }}
                    onClick={() => activate(r)}
                  >
                    <Icon name={e.kind === 'folder' ? 'folder' : 'file'} size={24} />
                    <span className="fp-name">{e.name}</span>
                    <span className="fp-meta">
                      {e.kind === 'folder'
                        ? e.items != null
                          ? formatItems(e.items)
                          : ''
                        : e.size != null
                          ? formatSize(e.size)
                          : ''}
                    </span>
                  </button>
                );
              })}
              {loading && slow ? <p className="fp-state">Opening the folder…</p> : null}
              {failed ? (
                <p className="fp-state is-error" role="alert">
                  <Icon name="warning" size={24} /> {ERROR_TEXT}
                </p>
              ) : null}
              {nothing ? <p className="fp-state">{emptyText ?? defaultEmptyText(pick, extensions)}</p> : null}
            </div>
          </section>
        </div>
        <HintBar hints={hints} className="fp-sheet-hints" />
      </div>
    </Overlay>
  );
}
