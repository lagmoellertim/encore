import { createElement, type HTMLAttributes, type ReactNode } from 'react';
import { cx } from '../lib';
import { Icon, type IconProps } from './foundations';

export interface PanelProps extends HTMLAttributes<HTMLElement> {
  tone?: 'default' | 'sunken';
  /** Accessible name; sunken panels also show it as an overline. */
  label?: string;
  showLabel?: boolean;
  as?: keyof HTMLElementTagNameMap;
}

/** Surface container. Depth comes from surface steps, never shadows. */
export function Panel({ tone = 'default', label, showLabel, as = 'div', className, children, ...rest }: PanelProps) {
  return createElement(
    as,
    { ...rest, className: cx('ah-panel', tone === 'sunken' && 'is-sunken', className), 'aria-label': label },
    label && showLabel !== false && tone === 'sunken' ? <span className="ah-overline">{label}</span> : null,
    children,
  );
}

export interface MenuItem { label: string; primary?: boolean; href?: string; onClick?: () => void }

export interface MenuProps {
  title?: string;
  items: MenuItem[];
  /** Defaults to the primary item. */
  focusedIndex?: number;
  /** Wrap in the pause scrim (dialog over the game). */
  scrim?: boolean;
  className?: string;
}

/** Dialog menu, e.g. the pause menu. */
export function Menu({ title, items, focusedIndex, scrim, className }: MenuProps) {
  const card = (
    <div className={cx('ah-menu', className)} role="dialog" aria-label={title}>
      {title ? <h2 className="ah-menu-title">{title}</h2> : null}
      {items.map((it, i) => {
        const cls = cx('ah-menu-item', 'ah-int', it.primary && 'is-primary', (focusedIndex != null ? focusedIndex === i : it.primary) && 'ah-focused');
        return it.href
          ? <a key={i} href={it.href} className={cls}>{it.label}</a>
          : <button key={i} type="button" className={cls} onClick={it.onClick}>{it.label}</button>;
      })}
    </div>
  );
  return scrim ? <div className="ah-menu-scrim">{card}</div> : card;
}

export interface EmptyStateProps { icon?: IconProps['name']; title: string; body?: string; children?: ReactNode; className?: string }

/** Say what is missing and what to do; put the action Button in children. */
export function EmptyState({ icon = 'heart', title, body, children, className }: EmptyStateProps) {
  return (
    <div className={cx('ah-empty', className)}>
      <Icon name={icon} size={64} strokeWidth={1.6} style={{ color: 'var(--ink-disabled)' }} />
      <span className="ah-empty-title">{title}</span>
      {body ? <span className="ah-empty-body">{body}</span> : null}
      {children}
    </div>
  );
}

export interface NoticeProps { tone?: 'warn' | 'info'; children: ReactNode; className?: string }

/** Inline warning/info. Says what will happen: "Nobody is on Part B. The guide vocal will sing it." */
export function Notice({ tone = 'warn', children, className }: NoticeProps) {
  return (
    <span className={cx('ah-notice', `ah-notice-${tone}`, className)} role={tone === 'warn' ? 'alert' : 'status'}>
      <Icon name={tone === 'warn' ? 'warning' : 'info'} size={24} />
      <span>{children}</span>
    </span>
  );
}
