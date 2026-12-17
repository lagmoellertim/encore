import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { cx } from '../../../design-system/encore';
import { SCROLL_STEP } from './aboutModel';

/**
 * A box that scrolls its content with translate3d (as FocusRegion does), with fades at the edges and a scroll pill
 * while there is more. `dep` resets it to the top. Reports whether the content overflows.
 */
export function useCardScroller(dep: unknown) {
  const box = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  const [y, setY] = useState(0);
  const [size, setSize] = useState({ box: 0, content: 0 });
  const max = Math.max(0, size.content - size.box);
  useLayoutEffect(() => {
    setY(0);
    const b = box.current;
    const i = inner.current;
    if (!b || !i) return;
    const measure = () => setSize({ box: b.clientHeight, content: i.offsetHeight });
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(i);
    ro.observe(b);
    return () => ro.disconnect();
  }, [dep]);
  const by = (d: number) => setY((v) => Math.max(0, Math.min(max, v + d)));
  const page = (dir: 1 | -1) => by(dir * Math.max(SCROLL_STEP, size.box - 80));
  // The pill: its length is the share in view (never under 48 px), its place follows the scroll.
  const track = size.box - 16; // the track is inset 8 px top and bottom (about.css)
  const thumb = max > 0 ? Math.max(48, (track * size.box) / size.content) : 0;
  const thumbTop = max > 0 ? (y / max) * (track - thumb) : 0;
  const view = (children: ReactNode) => (
    <div
      ref={box}
      className={cx('abt-scroll', y > 0 && 'is-scrolled', y < max && 'has-more', max > 0 && 'has-pill')}
      onWheel={(e) => by(e.deltaY)}
    >
      <div ref={inner} className="abt-scroll-inner" style={{ transform: `translate3d(0, ${-y}px, 0)` }}>
        {children}
      </div>
      {max > 0 ? (
        <div className="abt-pill-track" aria-hidden>
          <i className="abt-pill" style={{ height: thumb, transform: `translate3d(0, ${thumbTop}px, 0)` }} />
        </div>
      ) : null}
    </div>
  );
  return { view, by, page, overflows: max > 0 };
}
