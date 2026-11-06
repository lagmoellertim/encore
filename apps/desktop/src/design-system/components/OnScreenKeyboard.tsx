import { forwardRef, useCallback, useImperativeHandle, useMemo, useState, type CSSProperties, type KeyboardEvent } from 'react';
import { cx, type GlyphAction } from '../lib';
import { KeyButton } from './controls';

export type KeyboardLayer = 'letters' | 'digits';

export interface KeyItem {
  id: string;
  label: string;
  ch?: string;
  span?: number;
  /** Pad shortcut shown on the key, so it follows the pad family. */
  action?: GlyphAction;
}

export interface OnScreenKeyboardHandle {
  moveLeft: () => void;
  moveRight: () => void;
  moveUp: () => void;
  moveDown: () => void;
  pressCurrentKey: () => void;
  toggleLayer: () => void;
  getCurrentKey: () => KeyItem | undefined;
  getCoord: () => { row: number; col: number };
  setCoord: (coord: { row: number; col: number }) => void;
}

export interface OnScreenKeyboardProps {
  /** Current layer ('letters' | 'digits'). If omitted, managed internally. */
  layer?: KeyboardLayer;
  defaultLayer?: KeyboardLayer;
  onLayerChange?: (layer: KeyboardLayer) => void;
  /** Called when a key is pressed / confirmed. */
  onKeyPress?: (key: KeyItem) => void;
  /** Called when pressing Right from the rightmost key or when Done is pressed. */
  onLeaveRight?: () => void;
  /** Whether the keyboard has visual focus. Defaults to true. */
  focused?: boolean;
  /** ID of the focused key, or controlled focus. */
  focusedKey?: string;
  onFocusChange?: (keyId: string, row: number, col: number) => void;
  className?: string;
  style?: CSSProperties;
}

function chars(str: string): KeyItem[] {
  return str.split('').map((c) => ({
    id: c,
    label: c,
    ch: c.toLowerCase(),
  }));
}

function wideKey(id: string, label: string, span: number, extra: Partial<KeyItem> = {}): KeyItem[] {
  const item: KeyItem = { id, label, span, ...extra };
  return Array.from({ length: span }, () => item);
}

const LETTERS_ROWS: KeyItem[][] = [
  chars('ABCDEFGHI'),
  chars('JKLMNOPQR'),
  chars("STUVWXYZ'"),
  [
    ...wideKey('layer', '123', 2, { action: 'jumpPrev' }),
    ...wideKey('space', 'Space', 3, { action: 'jumpNext', ch: ' ' }),
    ...wideKey('del', 'Delete', 2, { action: 'secondary' }),
    ...wideKey('done', 'Done', 2),
  ],
];

const DIGITS_ROWS: KeyItem[][] = [
  chars('123456789'),
  chars("0'&-.,!?:"),
  [], // empty 3rd row
  [
    ...wideKey('layer', 'ABC', 2, { action: 'jumpPrev' }),
    ...wideKey('space', 'Space', 3, { action: 'jumpNext', ch: ' ' }),
    ...wideKey('del', 'Delete', 2, { action: 'secondary' }),
    ...wideKey('done', 'Done', 2),
  ],
];

export const OnScreenKeyboard = forwardRef<OnScreenKeyboardHandle, OnScreenKeyboardProps>(
  function OnScreenKeyboard(
    {
      layer: layerProp,
      defaultLayer = 'letters',
      onLayerChange,
      onKeyPress,
      onLeaveRight,
      focused = true,
      focusedKey,
      onFocusChange,
      className,
      style,
    },
    ref
  ) {
    const [internalLayer, setInternalLayer] = useState<KeyboardLayer>(defaultLayer);
    const currentLayer = layerProp ?? internalLayer;

    const [coord, setCoord] = useState<{ row: number; col: number }>({ row: 0, col: 0 });

  const grid = useMemo(() => (currentLayer === 'digits' ? DIGITS_ROWS : LETTERS_ROWS), [currentLayer]);

  const currentKey = grid[coord.row]?.[coord.col];

  const toggleLayer = useCallback(() => {
    const nextLayer: KeyboardLayer = currentLayer === 'letters' ? 'digits' : 'letters';
    if (layerProp === undefined) {
      setInternalLayer(nextLayer);
    }
    onLayerChange?.(nextLayer);

    setCoord((prev) => {
      // Bottom row (row 3) stays in place on the same key
      if (prev.row === 3) {
        return prev;
      }
      if (nextLayer === 'digits') {
        // Row 2 is empty in digits layer, clamp to row 1
        return {
          row: Math.min(prev.row, 1),
          col: Math.min(prev.col, 8),
        };
      }
      return prev;
    });
  }, [currentLayer, layerProp, onLayerChange]);

  const moveLeft = useCallback(() => {
    setCoord((prev) => {
      const row = grid[prev.row];
      if (!row) return prev;
      const curId = row[prev.col]?.id;
      let start = prev.col;
      while (start > 0 && row[start - 1]?.id === curId) {
        start--;
      }
      if (start > 0) {
        const prevKeyId = row[start - 1]?.id;
        let newCol = start - 1;
        while (newCol > 0 && row[newCol - 1]?.id === prevKeyId) {
          newCol--;
        }
        const nextCoord = { row: prev.row, col: newCol };
        const key = row[newCol];
        if (key) onFocusChange?.(key.id, nextCoord.row, nextCoord.col);
        return nextCoord;
      }
      return prev;
    });
  }, [grid, onFocusChange]);

  const moveRight = useCallback(() => {
    setCoord((prev) => {
      const row = grid[prev.row];
      if (!row) return prev;
      const curId = row[prev.col]?.id;
      let end = prev.col;
      while (end < 8 && row[end + 1]?.id === curId) {
        end++;
      }
      if (end < 8) {
        const nextCoord = { row: prev.row, col: end + 1 };
        const key = row[end + 1];
        if (key) onFocusChange?.(key.id, nextCoord.row, nextCoord.col);
        return nextCoord;
      }
      onLeaveRight?.();
      return prev;
    });
  }, [grid, onFocusChange, onLeaveRight]);

  const moveUp = useCallback(() => {
    setCoord((prev) => {
      if (currentLayer === 'digits' && prev.row === 3) {
        const nextCoord = { row: 1, col: prev.col };
        const key = grid[1]?.[prev.col];
        if (key) onFocusChange?.(key.id, 1, prev.col);
        return nextCoord;
      }
      if (prev.row > 0) {
        const nextCoord = { row: prev.row - 1, col: prev.col };
        const key = grid[prev.row - 1]?.[prev.col];
        if (key) onFocusChange?.(key.id, prev.row - 1, prev.col);
        return nextCoord;
      }
      return prev;
    });
  }, [currentLayer, grid, onFocusChange]);

  const moveDown = useCallback(() => {
    setCoord((prev) => {
      if (currentLayer === 'digits' && prev.row === 1) {
        const nextCoord = { row: 3, col: prev.col };
        const key = grid[3]?.[prev.col];
        if (key) onFocusChange?.(key.id, 3, prev.col);
        return nextCoord;
      }
      if (prev.row < 3) {
        const nextCoord = { row: prev.row + 1, col: prev.col };
        const key = grid[prev.row + 1]?.[prev.col];
        if (key) onFocusChange?.(key.id, prev.row + 1, prev.col);
        return nextCoord;
      }
      return prev;
    });
  }, [currentLayer, grid, onFocusChange]);

  const handlePressKey = useCallback(
    (key: KeyItem, targetRow?: number, targetCol?: number) => {
      if (targetRow !== undefined && targetCol !== undefined) {
        setCoord({ row: targetRow, col: targetCol });
        onFocusChange?.(key.id, targetRow, targetCol);
      }
      if (key.id === 'layer') {
        toggleLayer();
      } else if (key.id === 'done') {
        onKeyPress?.(key);
        onLeaveRight?.();
      } else {
        onKeyPress?.(key);
      }
    },
    [onFocusChange, onKeyPress, onLeaveRight, toggleLayer]
  );

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      moveLeft();
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      moveRight();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      moveUp();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      moveDown();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const cur = grid[coord.row]?.[coord.col];
      if (cur) handlePressKey(cur);
    } else if (e.key === '[' || e.key === 'lt') {
      e.preventDefault();
      toggleLayer();
    } else if (e.key === ']' || e.key === 'rt') {
      e.preventDefault();
      onKeyPress?.({ id: 'space', label: 'Space', ch: ' ' });
    }
  };

  useImperativeHandle(
    ref,
    () => ({
      moveLeft,
      moveRight,
      moveUp,
      moveDown,
      pressCurrentKey: () => {
        const cur = grid[coord.row]?.[coord.col];
        if (cur) handlePressKey(cur);
      },
      toggleLayer,
      getCurrentKey: () => grid[coord.row]?.[coord.col],
      getCoord: () => coord,
      setCoord: (c: { row: number; col: number }) => {
        setCoord(c);
        const k = grid[c.row]?.[c.col];
        if (k) onFocusChange?.(k.id, c.row, c.col);
      },
    }),
    [coord, grid, handlePressKey, moveDown, moveLeft, moveRight, moveUp, onFocusChange, toggleLayer]
  );

  const bottomKeys: KeyItem[] = useMemo(
    () => [
      { id: 'layer', label: currentLayer === 'digits' ? 'ABC' : '123', span: 2, action: 'jumpPrev' },
      { id: 'space', label: 'Space', span: 3, action: 'jumpNext', ch: ' ' },
      { id: 'del', label: 'Delete', span: 2, action: 'secondary' },
      { id: 'done', label: 'Done', span: 2 },
    ],
    [currentLayer]
  );

  const isDigits = currentLayer === 'digits';

  return (
    <div
      className={cx('ah-osk', className)}
      style={style}
      tabIndex={0}
      onKeyDown={handleKeyDown}
      role="group"
      aria-label="On-screen keyboard"
    >
      {/* Row 0 */}
      {grid[0].map((k, colIdx) => {
        const isFoc = focused && (focusedKey ? focusedKey === k.id : coord.row === 0 && coord.col === colIdx);
        return (
          <KeyButton
            key={`r0-${k.id}`}
            label={k.label}
            size="compact"
            focused={isFoc}
            onPress={() => handlePressKey(k, 0, colIdx)}
          />
        );
      })}

      {/* Row 1 */}
      {grid[1].map((k, colIdx) => {
        const isFoc = focused && (focusedKey ? focusedKey === k.id : coord.row === 1 && coord.col === colIdx);
        return (
          <KeyButton
            key={`r1-${k.id}`}
            label={k.label}
            size="compact"
            focused={isFoc}
            onPress={() => handlePressKey(k, 1, colIdx)}
          />
        );
      })}

      {/* Row 2: only on letters layer */}
      {!isDigits &&
        grid[2].map((k, colIdx) => {
          const isFoc = focused && (focusedKey ? focusedKey === k.id : coord.row === 2 && coord.col === colIdx);
          return (
            <KeyButton
              key={`r2-${k.id}`}
              label={k.label}
              size="compact"
              focused={isFoc}
              onPress={() => handlePressKey(k, 2, colIdx)}
            />
          );
        })}

      {/* Row 3 (bottom row): wide keys */}
      {bottomKeys.map((k) => {
        const isFoc =
          focused &&
          (focusedKey
            ? focusedKey === k.id
            : coord.row === 3 && grid[3]?.[coord.col]?.id === k.id);

        // Find the start column of this wide key in row 3
        const colStart = k.id === 'layer' ? 0 : k.id === 'space' ? 2 : k.id === 'del' ? 5 : 7;

        return (
          <KeyButton
            key={`r3-${k.id}`}
            label={k.label}
            action={k.action}
            span={k.span}
            size="compact"
            focused={isFoc}
            style={isDigits ? { gridRow: 4 } : undefined}
            onPress={() => handlePressKey(k, 3, colStart)}
          />
        );
      })}
    </div>
  );
});
