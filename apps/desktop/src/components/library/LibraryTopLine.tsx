import { ShelfBar, Icon, cx } from '../../design-system';

export interface LibraryTopLineProps {
  shelves: string[];
  activeShelf: string;
  currentSort: string;
  /** The top-line item that has focus, or null when the grid has it. 0-based over shelves, sort, search, settings. */
  focusedItem: number | null;
  onSelectShelf: (shelf: string) => void;
  onCycleSort: () => void;
  onOpenSearch: () => void;
  onOpenSettings: () => void;
}

/** The top line of the Library: shelves on the left, Sort, Search and Settings on the right. */
export function LibraryTopLine({
  shelves,
  activeShelf,
  currentSort,
  focusedItem,
  onSelectShelf,
  onCycleSort,
  onOpenSearch,
  onOpenSettings,
}: LibraryTopLineProps) {
  const sortItem = shelves.length;
  const searchItem = shelves.length + 1;
  const settingsItem = shelves.length + 2;

  return (
    <div
      style={{
        width: '100%',
        height: 52,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
      }}
    >
      <ShelfBar
        shelves={shelves}
        activeShelf={activeShelf}
        onSelectShelf={onSelectShelf}
        focusedShelf={focusedItem !== null && focusedItem < shelves.length ? shelves[focusedItem] : null}
      />
      <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
        {/* Sort Button */}
        <button
          type="button"
          data-action="sort"
          data-focus-id="topline-sort"
          className={cx('ah-topline-btn', 'ah-int', focusedItem === sortItem && 'ah-focused')}
          onClick={onCycleSort}
          aria-label={`Sort: ${currentSort}`}
        >
          <Icon name="sort" size={24} />
          <span>{currentSort}</span>
        </button>

        {/* Search Button */}
        <button
          type="button"
          data-action="search"
          data-focus-id="topline-search"
          className={cx('ah-topline-icon-btn', 'ah-int', focusedItem === searchItem && 'ah-focused')}
          onClick={onOpenSearch}
          aria-label="Search"
        >
          <Icon name="search" size={28} />
        </button>

        {/* Settings Button */}
        <button
          type="button"
          data-action="settings"
          data-focus-id="topline-settings"
          className={cx('ah-topline-icon-btn', 'ah-int', focusedItem === settingsItem && 'ah-focused')}
          onClick={onOpenSettings}
          aria-label="Settings"
        >
          <Icon name="gear" size={28} />
        </button>
      </div>
    </div>
  );
}
