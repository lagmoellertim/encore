import { useEffect, useRef, useState } from 'react';
import type { BoardPage } from './board';

export interface PageTabsProps {
  pages: BoardPage[];
  active: string;
  onSelect: (id: string) => void;
  onAdd: () => void;
  onRename: (id: string, name: string) => void;
  onRemove: (id: string) => void;
}

/** The pages of the overview, along the bottom: click to switch, double-click to rename, × to delete, + to add. */
export function PageTabs({ pages, active, onSelect, onAdd, onRename, onRemove }: PageTabsProps) {
  const [editing, setEditing] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const field = useRef<HTMLInputElement | null>(null);
  useEffect(() => {
    if (editing) {
      field.current?.focus();
      field.current?.select();
    }
  }, [editing]);
  // Asking before deleting a page lapses after a moment, or when another page is picked.
  useEffect(() => {
    if (!confirming) return;
    const timer = window.setTimeout(() => setConfirming(null), 3000);
    return () => window.clearTimeout(timer);
  }, [confirming]);

  return (
    <nav className="wb-pages" aria-label="Pages">
      {pages.map((page) => {
        const on = page.id === active;
        return (
          <div key={page.id} className={on ? 'wb-page is-on' : 'wb-page'}>
            {editing === page.id ? (
              <input
                ref={field}
                className="wb-page-field"
                defaultValue={page.name}
                aria-label="Page name"
                spellCheck={false}
                onKeyDown={(e) => {
                  e.stopPropagation();
                  if (e.key === 'Enter') {
                    onRename(page.id, e.currentTarget.value);
                    setEditing(null);
                  } else if (e.key === 'Escape') {
                    setEditing(null);
                  }
                }}
                onBlur={(e) => {
                  if (editing === page.id) onRename(page.id, e.currentTarget.value);
                  setEditing(null);
                }}
              />
            ) : (
              <button
                type="button"
                className="wb-page-name"
                aria-current={on ? 'page' : undefined}
                onClick={() => {
                  setConfirming(null);
                  onSelect(page.id);
                }}
                onDoubleClick={() => setEditing(page.id)}
                title="Double-click to rename"
              >
                {page.name}
                <span className="wb-page-count">{page.items.length}</span>
              </button>
            )}
            {pages.length > 1 && editing !== page.id ? (
              confirming === page.id ? (
                <button
                  type="button"
                  className="wb-page-x is-confirm"
                  onClick={() => {
                    setConfirming(null);
                    onRemove(page.id);
                  }}
                >
                  Delete?
                </button>
              ) : (
                <button type="button" className="wb-page-x" aria-label={`Delete ${page.name}`} onClick={() => setConfirming(page.id)}>
                  ×
                </button>
              )
            ) : null}
          </div>
        );
      })}
      <button type="button" className="wb-page-add" aria-label="Add page" onClick={onAdd}>
        +
      </button>
    </nav>
  );
}
