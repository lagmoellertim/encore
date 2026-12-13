import type { UpdateRowModel } from '../updateRow';

/** About's cards, opened from its rows. */
export type AboutCard = 'whats-new' | 'credits' | 'licences';
/** About's focusable rows, in order: the Updates row when it has an action, then the cards. */
export type AboutRowId = 'update' | AboutCard;

export function aboutRowIds(update?: UpdateRowModel | null): AboutRowId[] {
  return [...(update?.action ? (['update'] as const) : []), 'whats-new', 'credits', 'licences'];
}

/** Each card row's label and help text. */
export const ABOUT_ROWS: Record<AboutCard, { label: string; help: string }> = {
  'whats-new': { label: "What's new", help: 'What changed in each version of Encore, newest first.' },
  credits: { label: 'Credits', help: 'The people who made Encore and helped along the way.' },
  licences: {
    label: 'Licences',
    help: 'Encore is free software. These are the licences of the software it is built with.',
  },
};
