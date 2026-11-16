import { useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { Glyph, Icon } from '../../../design-system/encore';
import { LibraryApproved, type LibraryScenarioProps } from './LibraryApproved';
import { GetSongs } from '../get-songs/GetSongs';
import { GET_SONGS_SCENARIOS } from '../get-songs/scenarios';
import './get-songs-entry.css';

/*
 * The way into Get Songs (doc-33 decision 11, product owner 2026-11-16, "for now"): a *Get songs* pill next to
 * Settings in the Library's top line, on Menu (M). Settings keeps its pill for the mouse; on the pad and keyboard it
 * moves to Menu on Get Songs, so it's Menu twice from the Library.
 *
 * Get Songs opens in this frame; LB on Discover or B comes back to the Library, on the shelf and song it left.
 * The real LibraryView isn't changed: this wrapper places the pill beside the View's Settings pill and takes over
 * Menu, which the View reports as onOpenSettings.
 */

const STORE = GET_SONGS_SCENARIOS[0].props;

function log(name: string) {
  console.info(`[workbench library] ${name}`);
}

export function LibraryGetSongsEntry(props: LibraryScenarioProps) {
  const [where, setWhere] = useState<'library' | 'get-songs'>('library');
  const root = useRef<HTMLDivElement | null>(null);
  const [top, setTop] = useState<HTMLElement | null>(null);
  const [right, setRight] = useState(0);

  // The pill goes into the View's own top line (so Encore's tokens and the pill style apply), left of the Settings
  // pill, 12 px apart.
  useLayoutEffect(() => {
    const header = root.current?.querySelector<HTMLElement>('.encl-top');
    const settings = header?.querySelector<HTMLElement>('.encl-settings');
    if (!header || !settings) return;
    setTop(header);
    const place = () => setRight(settings.offsetWidth + 12);
    place();
    const ro = new ResizeObserver(place);
    ro.observe(settings);
    return () => ro.disconnect();
  }, []);

  const openGetSongs = () => setWhere('get-songs');

  return (
    <>
      {/* The Library stays mounted, so its shelf, sort and focus are there on return. */}
      <div
        ref={root}
        className="encl-gs-entry"
        style={where === 'library' ? undefined : { display: 'none' }}
        onClickCapture={(e) => {
          // A click on the Settings pill opens Settings; only Menu opens Get songs.
          if ((e.target as HTMLElement).closest('.encl-settings')) {
            e.stopPropagation();
            log('open settings');
          }
        }}
      >
        <LibraryApproved {...props} active={where === 'library'} onMenu={openGetSongs} />
        {top
          ? createPortal(
              <button type="button" className="enc-btn enc-pill-btn encl-getsongs" style={{ right }} onClick={openGetSongs}>
                <Icon name="download" size={22} />
                Get songs
                <Glyph action="menu" kind="small-box" />
              </button>,
              top
            )
          : null}
      </div>
      {where === 'get-songs' ? (
        <GetSongs {...STORE} knobs={{}} onBackToLibrary={() => setWhere('library')} onOpenSettings={() => log('open settings (from Get Songs)')} />
      ) : null}
    </>
  );
}
