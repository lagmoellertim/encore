// The hero show: the app's real screens in the order a song goes, stepped by Encore's own stepper. It advances on its
// own, pauses while hovered or off screen, and holds still for reduced motion.
(() => {
  const root = document.getElementById('demo');
  if (!root) return;
  const shots = [...root.querySelectorAll('.frame-screen img')];
  const steps = [...root.querySelectorAll('.steps li:not(.is-rule)')];
  const captions = [...root.querySelectorAll('.captions p')];
  // The light behind the screen follows each screen's color.
  const GLOW = ['#ff6b4a', '#ff6fb5', '#9c7bff', '#c0567a', '#ff6fb5'];
  const HOLD = 4200;
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  let current = 0,
    timer = 0,
    inView = false,
    hovered = false;

  function show(i) {
    current = (i + shots.length) % shots.length;
    shots.forEach((s, k) => s.classList.toggle('is-on', k === current));
    captions.forEach((c, k) => c.classList.toggle('is-on', k === current));
    steps.forEach((li, k) => {
      li.classList.remove('is-now');
      li.classList.toggle('is-past', k < current);
      li.querySelector('button').removeAttribute('aria-current');
    });
    void steps[current].offsetWidth; // restart the pill's fill
    steps[current].classList.add('is-now');
    steps[current].querySelector('button').setAttribute('aria-current', 'step');
    root.style.setProperty('--glow', GLOW[current]);
    run();
  }
  function run() {
    clearTimeout(timer);
    const going = inView && !hovered && !still.matches;
    root.classList.toggle('is-paused', !going);
    if (going) timer = setTimeout(() => show(current + 1), HOLD);
  }

  root.style.setProperty('--hold', HOLD + 'ms');
  steps.forEach((li, k) => li.querySelector('button').addEventListener('click', () => show(k)));
  root.addEventListener('mouseenter', () => ((hovered = true), run()));
  root.addEventListener('mouseleave', () => {
    hovered = false;
    show(current); // a fresh fill, so the pill and the timer agree
  });
  new IntersectionObserver(([e]) => {
    inView = e.isIntersecting;
    if (inView) show(current);
    else run();
  }).observe(root);
  show(still.matches ? 3 : 0);
})();
