import {
  hexToOklab,
  labDist,
  mixLab,
  calcBlendDuration,
  smoothstep,
  computeGradientStops,
  labCss,
  type OklabColor,
} from '../../apps/desktop/src/design-system/colorBlend.ts';

function assert(condition: boolean, msg: string) {
  if (!condition) {
    throw new Error(`Assertion failed: ${msg}`);
  }
}

function assertClose(a: number, b: number, eps: number = 1e-4, msg: string = '') {
  if (Math.abs(a - b) > eps) {
    throw new Error(`Expected ${a} to be close to ${b} (diff: ${Math.abs(a - b)} > ${eps}). ${msg}`);
  }
}

export function runColorBlendTests() {
  console.log('===> [Color Blend Test] Testing OKLab straight-line blend and duration formula...');

  // 1. Duration formula tests: 280 ms + 1400 ms * d, at most 700 ms
  console.log('  Testing duration formula...');
  assertClose(calcBlendDuration(0), 280, 1e-6, 'd=0 duration must be 280 ms');
  assertClose(calcBlendDuration(0.05), 350, 1e-6, 'd=0.05 duration must be 350 ms');
  assertClose(calcBlendDuration(0.1), 420, 1e-6, 'd=0.1 duration must be 420 ms');
  assertClose(calcBlendDuration(0.2), 560, 1e-6, 'd=0.2 duration must be 560 ms');
  assertClose(calcBlendDuration(0.3), 700, 1e-6, 'd=0.3 duration must be 700 ms');
  assertClose(calcBlendDuration(0.5), 700, 1e-6, 'd=0.5 duration must clamp to 700 ms');
  assertClose(calcBlendDuration(1.0), 700, 1e-6, 'd=1.0 duration must clamp to 700 ms');

  // 2. Intermediate colors lie on a straight OKLab line
  console.log('  Testing OKLab straight-line interpolation...');
  const testColorPairs: [string, string][] = [
    ['#E53935', '#1E88E5'], // Red to Blue
    ['#8E24AA', '#43A047'], // Purple to Green
    ['#26212F', '#D7FF3A'], // Dark purple to Lime
    ['#FFFFFF', '#000000'], // White to Black
    ['#1C1924', '#5B8CFF'], // Screen-default to Mic-blue
  ];

  for (const [hexA, hexB] of testColorPairs) {
    const P = hexToOklab(hexA);
    const Q = hexToOklab(hexB);
    const totalDist = labDist(P, Q);

    // Test across several intermediate t values in (0, 1)
    const tValues = [0.05, 0.1, 0.25, 0.33, 0.5, 0.67, 0.75, 0.9, 0.95];
    for (const t of tValues) {
      const M = mixLab(P, Q, t);

      // (a) Collinearity via triangle equality: dist(P, M) + dist(M, Q) === dist(P, Q)
      const distPM = labDist(P, M);
      const distMQ = labDist(M, Q);
      assertClose(
        distPM + distMQ,
        totalDist,
        1e-5,
        `Point M at t=${t} between ${hexA} and ${hexB} must lie on straight segment: distPM(${distPM}) + distMQ(${distMQ}) != totalDist(${totalDist})`
      );

      // (b) Proportion: distPM / totalDist === t
      if (totalDist > 1e-4) {
        assertClose(
          distPM / totalDist,
          t,
          1e-4,
          `Normalized distance distPM/totalDist must equal t=${t}`
        );
      }

      // (c) Exact component-wise linear progression: M[k] === P[k] + (Q[k] - P[k]) * t
      for (let k = 0; k < 3; k++) {
        const expectedVal = P[k] + (Q[k] - P[k]) * t;
        assertClose(
          M[k],
          expectedVal,
          1e-6,
          `Component ${k} at t=${t} between ${hexA} and ${hexB} must match exact linear formula`
        );
      }
    }
  }

  // 3. Smoothstep easing tests
  console.log('  Testing smoothstep easing...');
  assertClose(smoothstep(0), 0, 1e-6, 'smoothstep(0) === 0');
  assertClose(smoothstep(1), 1, 1e-6, 'smoothstep(1) === 1');
  assertClose(smoothstep(0.5), 0.5, 1e-6, 'smoothstep(0.5) === 0.5');
  assert(smoothstep(0.2) < 0.2, 'smoothstep(0.2) must ease in (< 0.2)');
  assert(smoothstep(0.8) > 0.8, 'smoothstep(0.8) must ease out (> 0.8)');

  // 4. Gradient stops test
  console.log('  Testing gradient stops computation...');
  const sampleTop = hexToOklab('#5B8CFF');
  const { top, bot } = computeGradientStops(sampleTop);
  assertClose(bot[0], top[0] - 0.055, 1e-6, 'Gradient bottom lightness must be top lightness - 0.055');
  assertClose(bot[1], top[1] * 0.96, 1e-6, 'Gradient bottom a must be scaled by 0.96');
  assertClose(bot[2], top[2] * 0.96, 1e-6, 'Gradient bottom b must be scaled by 0.96');

  // 5. CSS string formatting
  const css = labCss(sampleTop);
  assert(css.startsWith('oklab(') && css.endsWith(')'), `labCss output must be valid oklab(): got ${css}`);

  console.log('✓ All Color Blend unit tests PASSED!');
}

if (process.argv[1] && process.argv[1].endsWith('test-color-blend.ts')) {
  try {
    runColorBlendTests();
  } catch (e: any) {
    console.error('FAILED:', e);
    process.exit(1);
  }
}
