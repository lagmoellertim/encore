import { useState } from 'react';
import { MicColorPicker, Panel, Screen, SettingRow, SideNav, Slider, Stepper, cx, micColor, type Hint } from '../../../design-system/encore';
import { MIC_COLORS as COLOR_ORDER, type MicColor } from '../../../design-system/lib';
import { ScopeProvider, useAction } from '../../../input';
import { SECTIONS } from '../../../components/settings/useSettingsFocus';
import type { IdeaProps } from '../../registry';
import type { MicColorScenarioProps } from './scenarios';
import '../../../components/settings/settings.css';
import './mic-color.css';

/*
 * A mic's color on its Settings page, three ways (all with the edit mode, doc-5 §5 rule 3):
 * - Arrows: today's ‹ swatch name ›; A, then Left/Right step through the free colors.
 * - Swatch row: all 12 colors in the row. A starts choosing, Left/Right move along the free ones, A picks.
 * - Swatch grid: A opens a small 6 × 2 grid under the row; the arrows move in it, A picks, B closes.
 * Colors other mics use show that mic's number and can't be picked. The color applies as you move, B puts it back.
 * Exploration code: its own focus model; only the Color row does anything.
 */

export type Look = 'arrows' | 'row' | 'grid';

const GRID_COLS = 6;
const name = (c: MicColor) => c.charAt(0).toUpperCase() + c.slice(1);

export function MicColorPage(props: IdeaProps<MicColorScenarioProps> & { look: Look }) {
  return <MicColorPageState key={`${props.scenarioId}-${props.look}`} {...props} />;
}

function MicColorPageState({ look, mic, mics, knobs }: IdeaProps<MicColorScenarioProps> & { look: Look }) {
  const scope = 'mic-color';
  const showNames = knobs.names !== 'Focused one only';
  const [color, setColor] = useState<MicColor>(() => mics.find((m) => m.number === mic)?.color ?? 'grey');
  const [row, setRow] = useState(1);
  const [zone, setZone] = useState<'nav' | 'rows'>('rows');
  /** Choosing: the color before (for B); in the grid, the cell the cursor is on. */
  const [choosing, setChoosing] = useState<{ was: MicColor; at: number } | null>(null);

  const takenBy = new Map(mics.filter((m) => m.number !== mic).map((m) => [m.color, m.number] as const));
  const free = (c: MicColor) => !takenBy.has(c);

  const ROWS = ['Input', 'Color', 'Input level', 'Latency', 'Remove mic'];

  /** Next free color from index `i` in direction `d`, in a line (row and arrows) that wraps. */
  const nextFree = (i: number, d: number) => {
    for (let k = 1; k <= COLOR_ORDER.length; k++) {
      const j = (i + d * k + COLOR_ORDER.length * 4) % COLOR_ORDER.length;
      if (free(COLOR_ORDER[j])) return j;
    }
    return i;
  };
  /** In the grid: one cell in a direction, skipping taken cells, stopping at the edges. */
  const gridMove = (i: number, dir: string) => {
    const dx = dir === 'left' ? -1 : dir === 'right' ? 1 : 0;
    const dy = dir === 'up' ? -1 : dir === 'down' ? 1 : 0;
    let x = i % GRID_COLS;
    let y = Math.floor(i / GRID_COLS);
    const rows = Math.ceil(COLOR_ORDER.length / GRID_COLS);
    for (;;) {
      x += dx;
      y += dy;
      if (x < 0 || x >= GRID_COLS || y < 0 || y >= rows) return i;
      const j = y * GRID_COLS + x;
      if (j < COLOR_ORDER.length && free(COLOR_ORDER[j])) return j;
    }
  };

  const pick = (c: MicColor) => {
    console.log('[mic-color workbench] mic_set_color', mic, c);
    setColor(c);
  };

  useAction(
    'move',
    (dir) => {
      if (choosing) {
        const i = look === 'grid' ? choosing.at : COLOR_ORDER.indexOf(color);
        if (look === 'grid') {
          const j = gridMove(i, dir);
          setChoosing({ ...choosing, at: j });
          pick(COLOR_ORDER[j]);
        } else if (dir === 'left' || dir === 'right') {
          pick(COLOR_ORDER[nextFree(i, dir === 'left' ? -1 : 1)]);
        }
        return;
      }
      if (zone === 'nav') {
        if (dir === 'right') setZone('rows');
        return;
      }
      if (dir === 'up') setRow((r) => Math.max(0, r - 1));
      else if (dir === 'down') setRow((r) => Math.min(ROWS.length - 1, r + 1));
      else if (dir === 'left') setZone('nav');
    },
    { scope }
  );
  useAction(
    'confirm',
    () => {
      if (zone === 'nav') return setZone('rows');
      if (row !== 1) return;
      if (choosing) setChoosing(null);
      else setChoosing({ was: color, at: COLOR_ORDER.indexOf(color) });
    },
    { scope }
  );
  useAction(
    'back',
    () => {
      if (choosing) {
        pick(choosing.was);
        setChoosing(null);
      } else if (zone === 'rows') setZone('nav');
    },
    { scope }
  );

  const hints: Hint[] = choosing
    ? [
        { action: 'move', label: look === 'grid' ? 'Move' : 'Choose' },
        { action: 'confirm', label: 'Done' },
        { action: 'back', label: 'Cancel' },
      ]
    : zone === 'rows' && row === 1
      ? [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Change color' }, { action: 'back', label: 'Mics' }]
      : [{ action: 'move', label: 'Move' }, { action: 'back', label: 'Mics' }];

  const swatch = (c: MicColor, i: number, size: 'row' | 'grid') => {
    const by = takenBy.get(c);
    const current = c === color;
    const cursor = size === 'grid' && choosing?.at === i;
    return (
      <button
        key={c}
        type="button"
        className={cx('enc-btn', 'imc-swatch', `is-${size}`, current && 'is-current', cursor && 'is-cursor', by !== undefined && 'is-taken')}
        style={{ background: micColor(c) }}
        disabled={by !== undefined}
        aria-label={by !== undefined ? `${name(c)}, used by Mic ${by}` : name(c)}
        aria-pressed={current}
        onClick={(e) => {
          e.stopPropagation();
          pick(c);
          if (size === 'grid') setChoosing(null);
        }}
      >
        {by !== undefined && size === 'row' ? <span className="imc-swatch-num">{by}</span> : null}
      </button>
    );
  };

  const control = (() => {
    if (look === 'arrows') {
      return <MicColorPicker value={color} taken={[...takenBy.keys()]} onChange={pick} className={cx(choosing && 'imc-adjusting')} />;
    }
    if (look === 'row') {
      return (
        <div className={cx('imc-row', choosing && 'imc-adjusting')}>
          <div className="imc-strip">{COLOR_ORDER.map((c, i) => swatch(c, i, 'row'))}</div>
          {showNames || choosing ? <b className="imc-name">{name(color)}</b> : null}
        </div>
      );
    }
    return (
      <button
        type="button"
        className={cx('enc-btn', 'imc-chip', choosing && 'imc-adjusting')}
        onClick={(e) => {
          e.stopPropagation();
          setRow(1);
          setChoosing(choosing ? null : { was: color, at: COLOR_ORDER.indexOf(color) });
        }}
      >
        <i style={{ background: micColor(color) }} />
        <b>{name(color)}</b>
      </button>
    );
  })();

  const focusRow = (i: number) => {
    setZone('rows');
    setRow(i);
  };
  const f = (i: number) => zone === 'rows' && row === i && !(i === 1 && choosing);

  return (
    <ScopeProvider name={scope}>
      <div className="enc imc" data-screen="mic-color">
        <Screen variant="reduced" title="Settings" onBack={() => undefined} hints={hints}>
          <div className="enck-settings">
            <div className="enck-settings-nav">
              <SideNav items={SECTIONS.map((s) => ({ label: s.label, icon: s.icon }))} value={0} focusedIndex={zone === 'nav' ? 0 : undefined} />
            </div>
            <div className="enck-settings-rows">
              <div className="enck-settings-rows-inner">
                <div className="enck-overline">Mic {mic}</div>
                <SettingRow label="Input" sub="Focusrite 18i20 · Input 3" opens focused={f(0)} onFocus={() => focusRow(0)} />
                <div className="imc-color-row">
                  <SettingRow label="Color" focused={f(1)} className={cx(choosing && 'imc-row-adjusting')} onFocus={() => focusRow(1)}>
                    {control}
                  </SettingRow>
                  {look === 'grid' && choosing ? (
                    <div className="imc-pop" role="dialog" aria-label="Mic color">
                      <div className="imc-grid">{COLOR_ORDER.map((c, i) => swatch(c, i, 'grid'))}</div>
                      <div className="imc-pop-name">
                        {takenBy.has(COLOR_ORDER[choosing.at]) ? `${name(COLOR_ORDER[choosing.at])} · Mic ${takenBy.get(COLOR_ORDER[choosing.at])}` : name(COLOR_ORDER[choosing.at])}
                      </div>
                    </div>
                  ) : null}
                </div>
                <SettingRow label="Input level" focused={f(2)} onFocus={() => focusRow(2)}>
                  <Slider label="Input level" value={100} min={10} max={200} step={10} format={(v) => `${v}%`} />
                </SettingRow>
                <SettingRow label="Latency" focused={f(3)} onFocus={() => focusRow(3)}>
                  <Stepper label="Latency" value={45} min={0} max={300} step={5} format={(v) => `${v} ms`} />
                </SettingRow>
                <SettingRow label="Remove mic" action tone="danger" focused={f(4)} onFocus={() => focusRow(4)} />
              </div>
            </div>
            <Panel className="enck-settings-help">
              <h3 className="enck-help-title" style={{ margin: 0, fontSize: 25, fontWeight: 800 }}>
                Color
              </h3>
              <p style={{ margin: 0, fontSize: 22, lineHeight: 1.45, color: 'var(--enc-text-2)' }}>
                Pick the color of the ring on this mic. Colors other mics use are darkened.
              </p>
            </Panel>
          </div>
        </Screen>
      </div>
    </ScopeProvider>
  );
}
