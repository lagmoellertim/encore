import { useCallback, useEffect, useRef, useState } from 'react';
import { pickerList, pickerPlaces } from '../../services/api';
import type { PickerListing, PickerPlace, PickerPlaceKind } from '../../ipc/bindings';
import { FilePickerView, type FilePickerViewProps } from './FilePickerView';
import type { PathSeparator } from './filePickerModel';
import './file-picker.css';

/*
 * The file picker (doc-39), the container: loads the places once, lists a folder on every onOpen (showing
 * 'loading' meanwhile; a reply for a folder already left is dropped) and renders FilePickerView. The caller
 * gets the picked path from onPick, or onCancel.
 */

export interface FilePickerScreenProps extends Pick<
  FilePickerViewProps,
  'title' | 'lead' | 'pick' | 'extensions' | 'chooseLabel' | 'emptyText'
> {
  /** Where the caller's last pick was; used when it still exists. */
  last?: string;
  /** The caller's own start folder when there is no usable last one: Music or Downloads. Falls back to Home. */
  startIn: Extract<PickerPlaceKind, 'music' | 'downloads'>;
  onPick: (path: string) => void;
  onCancel: () => void;
}

const separatorOf = (places: PickerPlace[]): PathSeparator =>
  places.some((p) => p.path.includes('\\')) && !places.some((p) => p.path.startsWith('/')) ? '\\' : '/';

export function FilePickerScreen({ last, startIn, onPick, onCancel, ...props }: FilePickerScreenProps) {
  const [places, setPlaces] = useState<PickerPlace[] | null>(null);
  const [path, setPath] = useState<string | null>(null);
  const [listing, setListing] = useState<PickerListing | 'loading'>('loading');
  const wanted = useRef<string | null>(null);

  const open = useCallback((to: string) => {
    wanted.current = to;
    setPath(to);
    setListing('loading');
    pickerList(to)
      .then((l) => {
        if (wanted.current === to) setListing(l);
      })
      .catch(() => {
        if (wanted.current === to) setListing({ error: 'other' });
      });
  }, []);

  useEffect(() => {
    let gone = false;
    void (async () => {
      const list = await pickerPlaces().catch(() => [] as PickerPlace[]);
      if (gone) return;
      setPlaces(list);
      const home = list.find((p) => p.kind === 'home')?.path ?? list[0]?.path ?? '/';
      const own = list.find((p) => p.kind === startIn)?.path;
      for (const candidate of [last, own]) {
        if (!candidate) continue;
        const l = await pickerList(candidate).catch(() => null);
        if (gone) return;
        if (l && !('error' in l && l.error === 'not-found')) {
          wanted.current = candidate;
          setPath(candidate);
          setListing(l);
          return;
        }
      }
      open(home);
    })().catch(() => {
      // A failed start leaves the picker usable: show the root.
      if (!gone) {
        setPlaces((p) => p ?? []);
        open('/');
      }
    });
    return () => {
      gone = true;
    };
    // The start is decided once, when the sheet opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (!places || path === null) return null;
  // The sheet sits next to the screen that opened it, so it brings the design tokens (.enc) in its own clear layer.
  return (
    <div className="enc fp-host">
      <FilePickerView
        {...props}
        places={places}
        path={path}
        listing={listing}
        pathSeparator={separatorOf(places)}
        onOpen={open}
        onPick={onPick}
        onCancel={onCancel}
      />
    </div>
  );
}
