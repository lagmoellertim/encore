import assert from 'node:assert';
import { computeFittedVideoGeometry, drawSoftBlurFrame } from './videoBackdropUtils.ts';

function runTests() {
  console.log('Testing VideoBackdrop logic...');

  // 1. A 4:3 video on a 1920x1080 (16:9) screen:
  // Shows whole at full height, with soft blur at sides (pillarbox) and nothing cropped
  {
    const geo = computeFittedVideoGeometry(1920, 1080, 4, 3);
    assert.strictEqual(geo.h, 1080, '4:3 video must have full height (1080)');
    assert.strictEqual(geo.w, 1440, '4:3 video width at 1080h must be 1440');
    assert.strictEqual(geo.x, 240, '4:3 video must be horizontally centered (x=240)');
    assert.strictEqual(geo.y, 0, '4:3 video y must be 0');
    assert.strictEqual(geo.isPillarbox, true, '4:3 video must be detected as pillarbox');
    assert.strictEqual(geo.isLetterbox, false, '4:3 video is not letterbox');
    assert(
      geo.maskStyle.maskImage.includes('to right') && geo.maskStyle.maskImage.includes('28px'),
      '4:3 video must fade edges over 28px horizontally'
    );
    console.log('✓ Test 1 passed: 4:3 video shows whole at full height with side fade');
  }

  // 2. A square video (1:1) on a 1920x1080 screen:
  // Shows whole at full height, soft blur at sides
  {
    const geo = computeFittedVideoGeometry(1920, 1080, 1000, 1000);
    assert.strictEqual(geo.h, 1080, 'Square video must have full height (1080)');
    assert.strictEqual(geo.w, 1080, 'Square video must have 1080 width');
    assert.strictEqual(geo.x, 420, 'Square video must be horizontally centered (x=420)');
    assert.strictEqual(geo.y, 0, 'Square video y must be 0');
    assert.strictEqual(geo.isPillarbox, true, 'Square video must be pillarboxed');
    assert.strictEqual(geo.isLetterbox, false, 'Square video is not letterbox');
    assert(
      geo.maskStyle.maskImage.includes('to right') && geo.maskStyle.maskImage.includes('28px'),
      'Square video must fade edges over 28px horizontally'
    );
    console.log('✓ Test 2 passed: Square video shows whole at full height with side fade');
  }

  // 3. A video wider than 16:9 (e.g. 21:9) on a 1920x1080 screen:
  // Shows whole at full width with blur above and below (letterbox)
  {
    const geo = computeFittedVideoGeometry(1920, 1080, 21, 9);
    assert.strictEqual(geo.w, 1920, 'Wide video must have full width (1920)');
    const expectedH = Math.round((1920 * 9) / 21); // ~823
    assert.strictEqual(geo.h, expectedH, 'Wide video height calculated correctly');
    assert.strictEqual(geo.x, 0, 'Wide video x must be 0');
    assert.strictEqual(geo.y, Math.round((1080 - expectedH) / 2), 'Wide video centered vertically');
    assert.strictEqual(geo.isPillarbox, false, 'Wide video is not pillarbox');
    assert.strictEqual(geo.isLetterbox, true, 'Wide video must be letterbox');
    assert(
      geo.maskStyle.maskImage.includes('to bottom') && geo.maskStyle.maskImage.includes('28px'),
      'Wide video must fade edges over 28px vertically'
    );
    console.log('✓ Test 3 passed: Video wider than 16:9 shows whole at full width with top/bottom fade');
  }

  // 4. A 16:9 video on a 1920x1080 screen:
  // Fills the window with no blur visible
  {
    const geo = computeFittedVideoGeometry(1920, 1080, 1920, 1080);
    assert.strictEqual(geo.w, 1920, '16:9 video fills width');
    assert.strictEqual(geo.h, 1080, '16:9 video fills height');
    assert.strictEqual(geo.x, 0, 'x is 0');
    assert.strictEqual(geo.y, 0, 'y is 0');
    assert.strictEqual(geo.isPillarbox, false, 'no pillarbox');
    assert.strictEqual(geo.isLetterbox, false, 'no letterbox');
    assert.strictEqual(geo.maskStyle.maskImage, 'none', 'no mask fading when exactly fitted');
    console.log('✓ Test 4 passed: 16:9 video fills window with no mask/blur visible');
  }

  // 5. Responsive window sizes: 2560x1080 and 1280x720
  {
    // 2560x1080 with 16:9 video:
    const geoUltraWide = computeFittedVideoGeometry(2560, 1080, 1920, 1080);
    assert.strictEqual(geoUltraWide.w, 1920, 'Stays whole (1920px)');
    assert.strictEqual(geoUltraWide.h, 1080, 'Full height (1080px)');
    assert.strictEqual(geoUltraWide.x, 320, 'Centered horizontally');
    assert.strictEqual(geoUltraWide.isPillarbox, true, 'Pillarboxed on ultrawide');
    assert(geoUltraWide.maskStyle.maskImage.includes('to right'), 'Fade edges on sides');

    // 1280x720 with 16:9 video:
    const geo720p = computeFittedVideoGeometry(1280, 720, 1920, 1080);
    assert.strictEqual(geo720p.w, 1280, 'Fills 720p width');
    assert.strictEqual(geo720p.h, 720, 'Fills 720p height');
    assert.strictEqual(geo720p.x, 0, 'x=0');
    assert.strictEqual(geo720p.isPillarbox, false);
    assert.strictEqual(geo720p.isLetterbox, false);
    console.log('✓ Test 5 passed: Sizing at 2560x1080 and 1280x720 preserves aspect and reaches edges');
  }

  // 6. Soft blur blending & reduced motion logic:
  {
    let recordedAlpha = 0;
    let drawCalls = 0;
    const mockCtx = {
      save: () => {},
      restore: () => {},
      set globalAlpha(val: number) {
        recordedAlpha = val;
      },
      get globalAlpha() {
        return recordedAlpha;
      },
      drawImage: () => {
        drawCalls++;
      },
    } as unknown as CanvasRenderingContext2D;

    // First frame: draws with globalAlpha = 1.0
    const firstFrameDrew = drawSoftBlurFrame(mockCtx, {} as any, 1920, 1080, true, false);
    assert.strictEqual(firstFrameDrew, true);
    assert.strictEqual(recordedAlpha, 1.0, 'First frame must draw with 1.0 alpha');

    // Second frame: blends with globalAlpha = 0.05 (5% blend per frame)
    const secondFrameDrew = drawSoftBlurFrame(mockCtx, {} as any, 1920, 1080, false, false);
    assert.strictEqual(secondFrameDrew, true);
    assert.strictEqual(recordedAlpha, 0.05, 'Subsequent frames must blend at 5% (0.05 alpha)');

    // Reduced motion: freezes soft blur updates during song
    const reducedMotionDrew = drawSoftBlurFrame(mockCtx, {} as any, 1920, 1080, false, true);
    assert.strictEqual(reducedMotionDrew, false, 'Reduced motion must skip blur updates on subsequent frames');
    console.log('✓ Test 6 passed: Soft blur alpha blending (1.0 first, 0.05 next) and reduced motion freeze');
  }

  console.log('All VideoBackdrop tests passed successfully!');
}

runTests();

// Baked-in black bars: found when the same on both sides, ignored otherwise.
import { detectFrameBars, frameCrop, mergeFrameBars } from './videoBackdropUtils.ts';
{
  const w = 128;
  const h = 72;
  const frame = (dark: (x: number, y: number) => boolean) => {
    const d = new Uint8ClampedArray(w * h * 4);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const v = dark(x, y) ? 8 : 120;
        const i = (y * w + x) * 4;
        d[i] = d[i + 1] = d[i + 2] = v;
        d[i + 3] = 255;
      }
    }
    return d;
  };

  // A 2.39:1 film in a 16:9 file: 9 black rows top and bottom.
  const bars = detectFrameBars(
    frame((_, y) => y < 9 || y >= h - 9),
    w,
    h
  )!;
  assert.strictEqual(bars.y, 10 / h, 'bars plus the mixed edge row');
  assert.strictEqual(bars.x, 0);
  const crop = frameCrop(bars, 1920, 1080);
  assert.deepStrictEqual(crop, { x: 0, y: 150, w: 1920, h: 780 });

  // Dark sky at the top only: the bar can be no thicker than the bright bottom allows.
  const sky = detectFrameBars(
    frame((_, y) => y < 20),
    w,
    h
  )!;
  assert.strictEqual(sky.y, 0);

  // A black frame says nothing; bars only get thinner over the song.
  assert.strictEqual(
    detectFrameBars(
      frame(() => true),
      w,
      h
    ),
    null
  );
  assert.deepStrictEqual(mergeFrameBars({ y: 0.2, x: null }, { y: 0.1, x: 0 }), { y: 0.1, x: 0 });
  assert.deepStrictEqual(mergeFrameBars({ y: 0.1, x: 0 }, null), { y: 0.1, x: 0 });
  // Thin edges are left alone.
  assert.deepStrictEqual(frameCrop({ y: 0.01, x: null }, 1920, 1080), { x: 0, y: 0, w: 1920, h: 1080 });
  console.log('✓ Baked-in black bars detected and cropped');
}
