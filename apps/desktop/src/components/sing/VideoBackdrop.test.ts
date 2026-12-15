import assert from 'node:assert';
import { computeFittedVideoGeometry, drawSoftBlurFrame } from './videoBackdropUtils.ts';

function runTests() {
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
  }

  // 4b. Close to the screen's shape (a 16:9 video with its thin baked-in frame cut off, or a
  // 1.85:1 film): fills the screen, cut a little at the edges, with no blur bands.
  {
    for (const [vw, vh] of [
      [1860, 1005],
      [185, 100],
    ]) {
      const geo = computeFittedVideoGeometry(1920, 1080, vw, vh);
      assert.strictEqual(geo.h, 1080, `${vw}x${vh} fills the height`);
      assert(geo.w >= 1920, `${vw}x${vh} covers the width`);
      assert.strictEqual(geo.x, Math.round((1920 - geo.w) / 2), `${vw}x${vh} is centred`);
      assert.strictEqual(geo.isLetterbox, false, `${vw}x${vh} is not letterboxed`);
      assert.strictEqual(geo.maskStyle.maskImage, 'none', `${vw}x${vh} has no edge fade`);
    }
    // 2:1 is too far from 16:9 to cut: it stays whole, letterboxed.
    assert.strictEqual(computeFittedVideoGeometry(1920, 1080, 2, 1).isLetterbox, true);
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
  }

  // 6. Soft blur blending & reduced motion logic:
  {
    let recordedAlpha = 0;
    const mockCtx = {
      save: () => {},
      restore: () => {},
      set globalAlpha(val: number) {
        recordedAlpha = val;
      },
      get globalAlpha() {
        return recordedAlpha;
      },
      drawImage: () => {},
    } as unknown as CanvasRenderingContext2D;

    // First frame: draws with globalAlpha = 1.0
    const firstFrameDrew = drawSoftBlurFrame(mockCtx, {} as unknown as CanvasImageSource, 1920, 1080, true, false);
    assert.strictEqual(firstFrameDrew, true);
    assert.strictEqual(recordedAlpha, 1.0, 'First frame must draw with 1.0 alpha');

    // Second frame: blends with globalAlpha = 0.05 (5% blend per frame)
    const secondFrameDrew = drawSoftBlurFrame(mockCtx, {} as unknown as CanvasImageSource, 1920, 1080, false, false);
    assert.strictEqual(secondFrameDrew, true);
    assert.strictEqual(recordedAlpha, 0.05, 'Subsequent frames must blend at 5% (0.05 alpha)');

    // Reduced motion: freezes soft blur updates during song
    const reducedMotionDrew = drawSoftBlurFrame(mockCtx, {} as unknown as CanvasImageSource, 1920, 1080, false, true);
    assert.strictEqual(reducedMotionDrew, false, 'Reduced motion must skip blur updates on subsequent frames');
  }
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
  assert.deepStrictEqual(frameCrop({ y: 0.005, x: null }, 1920, 1080), { x: 0, y: 0, w: 1920, h: 1080 });
}

// A thin black frame on every side of a 16:9 video (about 26 px left and right, 30 px top and
// bottom), measured on the 256 px copy: cut on both axes, and what is left fills the screen.
{
  const w = 256;
  const h = 144;
  const d = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const dark = y < 4 || y >= h - 4 || x < 3 || x >= w - 3;
      const v = dark ? 8 : 120;
      const i = (y * w + x) * 4;
      d[i] = d[i + 1] = d[i + 2] = v;
      d[i + 3] = 255;
    }
  }
  const bars = detectFrameBars(d, w, h)!;
  const crop = frameCrop(bars, 1920, 1080);
  assert(crop.x > 0 && crop.y > 0, 'the frame is cut on both axes');
  const geo = computeFittedVideoGeometry(1920, 1080, crop.w, crop.h);
  assert.strictEqual(geo.isLetterbox || geo.isPillarbox, false, 'the cut picture fills the screen');
  assert(geo.w >= 1920 && geo.h >= 1080, 'no band of blur is left');
}

// The bars message from the app's video stream.
{
  const { parseBarsMessage } = await import('./videoBackdropUtils.ts');
  assert.deepStrictEqual(parseBarsMessage('{"bars":{"x":0.0117,"y":0.0278}}'), { x: 0.0117, y: 0.0278 });
  assert.strictEqual(parseBarsMessage('{"bars":null}'), null, 'not measured: measure live');
  assert.strictEqual(parseBarsMessage('{"bars":{"x":"a","y":1}}'), null);
  assert.strictEqual(parseBarsMessage('{"other":1}'), undefined, 'not a bars message');
  assert.strictEqual(parseBarsMessage('not json'), undefined);
}
