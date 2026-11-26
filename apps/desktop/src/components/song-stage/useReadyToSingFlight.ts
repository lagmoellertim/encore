import { useLayoutEffect, type RefObject } from 'react';
import './ready-to-sing.css';

/*
 * The flight from Get Ready into Sing (Encore, 2026-11-15): Start turns the same stage into the Sing screen. The song
 * card shrinks into the cover by Sing's title; each singer's row slides and shrinks into their score pill at the top,
 * one after the other; the lanes, overview and lyrics rise in behind (ready-to-sing.css). Both screens are drawn
 * while it runs: Get Ready in `.encrs-gr` under Sing in `.encrs-sing`, inside `wrapRef` (`.encrs`, with
 * data-phase), and the moving copies go into `flightRef`. `onLanded` is called once everything has landed.
 */

/** The camera ease Encore's other screen moves use. */
const CAMERA = 'cubic-bezier(0.65, 0, 0.25, 1)';
const CARD_MS = 760;
const ROW_MS = 720;
const ROW_STAGGER = 45;

export type ReadyToSingPhase = 'ready' | 'flying' | 'sing';

export function useReadyToSingFlight(
  phase: ReadyToSingPhase,
  wrapRef: RefObject<HTMLElement | null>,
  flightRef: RefObject<HTMLElement | null>,
  onLanded: () => void
) {
  // Measured once both screens are drawn, Get Ready underneath and Sing (still see-through) on top.
  useLayoutEffect(() => {
    if (phase !== 'flying') return;
    const wrap = wrapRef.current;
    const flight = flightRef.current;
    const gr = wrap?.querySelector<HTMLElement>('.encrs-gr');
    const sing = wrap?.querySelector<HTMLElement>('.encrs-sing');
    // Nothing to fly between, or a hidden window (no frames drawn): land at once, so Get Ready never stays behind.
    if (!wrap || !flight || !gr || !sing || document.hidden) {
      onLanded();
      return;
    }

    const W = wrap.getBoundingClientRect();
    const k = W.width / (wrap.offsetWidth || W.width) || 1;
    const box = (el: Element) => {
      const r = el.getBoundingClientRect();
      return { x: (r.left - W.left) / k, y: (r.top - W.top) / k, w: r.width / k, h: r.height / k };
    };
    const place = (el: HTMLElement, b: ReturnType<typeof box>) =>
      Object.assign(el.style, { left: `${b.x}px`, top: `${b.y}px`, width: `${b.w}px`, height: `${b.h}px` });
    const frames = (a: ReturnType<typeof box>, b: ReturnType<typeof box>) => [
      { left: `${a.x}px`, top: `${a.y}px`, width: `${a.w}px`, height: `${a.h}px` },
      { left: `${b.x}px`, top: `${b.y}px`, width: `${b.w}px`, height: `${b.h}px` },
    ];

    const hidden: HTMLElement[] = [];
    const hide = (el: HTMLElement) => {
      el.style.visibility = 'hidden';
      hidden.push(el);
    };
    const anims: Animation[] = [];
    let longest = 0;

    // The song card shrinks into the cover by Sing's title; the coloured card fades as it goes, the cover lands.
    const grCard = gr.querySelector<HTMLElement>('.encg-card');
    const grCover = grCard?.querySelector<HTMLElement>('img, .encg-cover-none');
    const singCover = sing.querySelector<HTMLElement>('.encs-title img');
    const singText = sing.querySelector<HTMLElement>('.encs-title > div');
    if (grCard && grCover && singCover) {
      const from = box(grCard);
      const coverFrom = box(grCover);
      const to = box(singCover);
      const card = document.createElement('div');
      card.className = 'encrs-card';
      place(card, from);
      const cover = document.createElement('img');
      cover.className = 'encrs-cover';
      cover.src = (grCover as HTMLImageElement).src ?? '';
      place(cover, coverFrom);
      flight.append(card, cover);
      hide(grCard);
      singCover.style.opacity = '0';
      anims.push(
        card.animate(
          [
            { ...frames(from, to)[0], borderRadius: '28px', opacity: 1 },
            { opacity: 1, offset: 0.45 },
            { ...frames(from, to)[1], borderRadius: '16px', opacity: 0 },
          ],
          { duration: CARD_MS, easing: CAMERA, fill: 'forwards' }
        ),
        cover.animate([frames(coverFrom, to)[0], frames(coverFrom, to)[1]], {
          duration: CARD_MS,
          easing: CAMERA,
          fill: 'forwards',
        })
      );
      anims[anims.length - 1].finished.then(() => (singCover.style.opacity = '')).catch(() => {});
      if (singText)
        anims.push(
          singText.animate(
            [
              { opacity: 0, translate: '-16px 0' },
              { opacity: 1, translate: '0 0' },
            ],
            {
              duration: 420,
              delay: CARD_MS - 260,
              easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)',
              fill: 'backwards',
            }
          )
        );
      longest = Math.max(longest, CARD_MS + 160);
    }

    // Each singer's row slides and shrinks into their score pill: the row's face fades out, the pill's fades in.
    gr.querySelectorAll<HTMLElement>('.encg-row[data-mic]').forEach((row, i) => {
      const target = sing.querySelector<HTMLElement>(`.encs-card[data-mic="${row.dataset.mic}"]`);
      if (!target) return;
      const from = box(row);
      const to = box(target);
      const ghost = document.createElement('div');
      ghost.className = 'encrs-row';
      place(ghost, from);
      const rowFace = row.cloneNode(true) as HTMLElement;
      rowFace.classList.remove('is-focus', 'is-held');
      Object.assign(rowFace.style, { width: `${from.w}px`, height: `${from.h}px` });
      const pillFace = target.cloneNode(true) as HTMLElement;
      Object.assign(pillFace.style, { width: `${to.w}px`, height: `${to.h}px`, marginLeft: '0' });
      ghost.append(rowFace, pillFace);
      flight.append(ghost);
      hide(row);
      target.style.opacity = '0';
      const delay = 80 + i * ROW_STAGGER;
      const opts = { duration: ROW_MS, delay, easing: CAMERA, fill: 'both' as const };
      const move = ghost.animate(
        [
          { ...frames(from, to)[0], borderRadius: '16px', backgroundColor: '#211d1a' },
          { ...frames(from, to)[1], borderRadius: '20px', backgroundColor: 'rgba(33, 29, 26, 0.86)' },
        ],
        opts
      );
      anims.push(
        move,
        rowFace.animate([{ opacity: 1 }, { opacity: 0, offset: 0.45 }, { opacity: 0 }], opts),
        pillFace.animate([{ opacity: 0 }, { opacity: 0, offset: 0.5 }, { opacity: 1 }], opts)
      );
      move.finished.then(() => (target.style.opacity = '')).catch(() => {});
      longest = Math.max(longest, delay + ROW_MS);
    });

    const done = window.setTimeout(() => onLanded(), longest + 120);
    return () => {
      window.clearTimeout(done);
      anims.forEach((a) => a.cancel());
      flight.replaceChildren();
      hidden.forEach((el) => (el.style.visibility = ''));
      sing.querySelectorAll<HTMLElement>('.encs-card, .encs-title img').forEach((el) => (el.style.opacity = ''));
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [phase]);
}
