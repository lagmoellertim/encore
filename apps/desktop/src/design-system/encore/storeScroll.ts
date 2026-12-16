type Axis = 'scrollLeft' | 'scrollTop';
type Glide = { target: number; frame: number };
const glides = new WeakMap<HTMLElement, Glide>();

export function stopGlide(box: HTMLElement) {
  const glide = glides.get(box);
  if (!glide) return;
  cancelAnimationFrame(glide.frame);
  glides.delete(box);
}

// Each Discover scroller moves on one axis. Retarget the same animation on
// key repeat, using its destination rather than a half-finished scroll offset.
export function reveal(box: HTMLElement, axis: Axis, min: number, max: number, still = false) {
  const active = glides.get(box);
  const limit = axis === 'scrollLeft' ? box.scrollWidth - box.clientWidth : box.scrollHeight - box.clientHeight;
  const destination = active?.target ?? box[axis];
  const target = Math.max(0, Math.min(limit, Math.max(min, Math.min(max, destination))));
  if (still || document.hidden || window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
    stopGlide(box);
    box[axis] = target;
    return;
  }
  if (active) {
    active.target = target;
    return;
  }
  let position = box[axis];
  if (Math.abs(position - target) < 1) return;
  const glide = { target, frame: 0 };
  let last = performance.now();
  const step = (now: number) => {
    if (!box.isConnected) {
      glides.delete(box);
      return;
    }
    const distance = glide.target - position;
    if (Math.abs(distance) < 1) {
      box[axis] = glide.target;
      glides.delete(box);
      return;
    }
    // Keep fractional progress even when WebKit rounds scroll offsets.
    position += distance * (1 - Math.exp(-Math.max(0, now - last) / 52));
    last = now;
    box[axis] = position;
    glide.frame = requestAnimationFrame(step);
  };
  glides.set(box, glide);
  glide.frame = requestAnimationFrame(step);
}
