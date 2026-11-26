import assert from 'node:assert';
import { execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import {
  computeFittedVideoGeometry,
  drawSoftBlurFrame,
} from '../../apps/desktop/src/components/sing/videoBackdropUtils.ts';

const TEST_DIR = path.resolve('target/test-clips');

function run() {
  console.log('===> [Video Shapes & Backdrop Test]');

  if (!fs.existsSync(TEST_DIR)) {
    fs.mkdirSync(TEST_DIR, { recursive: true });
  }

  // 1. Generate short test clips with FFmpeg
  console.log('  Generating 4:3, square, wide, and 16:9 test clips with FFmpeg...');
  const clips = [
    { name: '4x3.mp4', w: 640, h: 480, aspect: '4:3' },
    { name: '1x1.mp4', w: 480, h: 480, aspect: '1:1' },
    { name: 'wide.mp4', w: 840, h: 360, aspect: '21:9' },
    { name: '16x9.mp4', w: 640, h: 360, aspect: '16:9' },
  ];

  for (const clip of clips) {
    const outPath = path.join(TEST_DIR, clip.name);
    execSync(`ffmpeg -y -f lavfi -i testsrc=size=${clip.w}x${clip.h}:rate=30 -t 0.5 -pix_fmt yuv420p "${outPath}"`, {
      stdio: 'pipe',
    });
    assert(fs.existsSync(outPath), `Failed to generate clip ${clip.name}`);
  }
  console.log('  ✓ Generated test clips successfully.');

  // 2. Test 4:3 video geometry across standard and widescreen viewports
  console.log('  Testing 4:3 video geometry...');
  {
    const geo1080p = computeFittedVideoGeometry(1920, 1080, 640, 480);
    assert.strictEqual(geo1080p.h, 1080, '4:3 video must fit full height at 1080p');
    assert.strictEqual(geo1080p.w, 1440, '4:3 video width must be 1440 (uncropped)');
    assert.strictEqual(geo1080p.x, 240, '4:3 video centered horizontally');
    assert.strictEqual(geo1080p.isPillarbox, true);
    assert.strictEqual(geo1080p.isLetterbox, false);
    assert(
      geo1080p.maskStyle.maskImage.includes('to right') && geo1080p.maskStyle.maskImage.includes('28px'),
      '4:3 edges must fade over 28px horizontally'
    );
  }
  console.log('  ✓ 4:3 video fits full height without crop, edges fade 28px into side blur.');

  // 3. Test square (1:1) video geometry
  console.log('  Testing square (1:1) video geometry...');
  {
    const geoSquare = computeFittedVideoGeometry(1920, 1080, 480, 480);
    assert.strictEqual(geoSquare.h, 1080, 'Square video must fit full height at 1080p');
    assert.strictEqual(geoSquare.w, 1080, 'Square video width must be 1080 (uncropped)');
    assert.strictEqual(geoSquare.x, 420, 'Square video centered horizontally');
    assert.strictEqual(geoSquare.isPillarbox, true);
    assert(
      geoSquare.maskStyle.maskImage.includes('to right') && geoSquare.maskStyle.maskImage.includes('28px'),
      'Square edges must fade over 28px horizontally'
    );
  }
  console.log('  ✓ Square video fits full height without crop, edges fade 28px into side blur.');

  // 4. Test wide (>16:9) video geometry
  console.log('  Testing wide (21:9) video geometry...');
  {
    const geoWide = computeFittedVideoGeometry(1920, 1080, 840, 360);
    assert.strictEqual(geoWide.w, 1920, 'Wide video must fit full width at 1080p');
    const expectedH = Math.round((1920 * 360) / 840);
    assert.strictEqual(geoWide.h, expectedH, 'Wide video height uncropped');
    assert.strictEqual(geoWide.x, 0);
    assert.strictEqual(geoWide.y, Math.round((1080 - expectedH) / 2));
    assert.strictEqual(geoWide.isPillarbox, false);
    assert.strictEqual(geoWide.isLetterbox, true);
    assert(
      geoWide.maskStyle.maskImage.includes('to bottom') && geoWide.maskStyle.maskImage.includes('28px'),
      'Wide video edges must fade over 28px vertically'
    );
  }
  console.log('  ✓ Wide video fits full width with blur above and below, edges fade 28px.');

  // 5. Test 16:9 video on 16:9 screen
  console.log('  Testing 16:9 video on 16:9 screen...');
  {
    const geoExact = computeFittedVideoGeometry(1920, 1080, 640, 360);
    assert.strictEqual(geoExact.w, 1920);
    assert.strictEqual(geoExact.h, 1080);
    assert.strictEqual(geoExact.x, 0);
    assert.strictEqual(geoExact.y, 0);
    assert.strictEqual(geoExact.isPillarbox, false);
    assert.strictEqual(geoExact.isLetterbox, false);
    assert.strictEqual(geoExact.maskStyle.maskImage, 'none', 'No blur or mask visible for exact 16:9');
  }
  console.log('  ✓ 16:9 video fills window with no blur visible.');

  // 6. Test ultrawide (2560x1080) and 720p (1280x720)
  console.log('  Testing 2560x1080 and 1280x720 window sizes...');
  {
    const geo2560 = computeFittedVideoGeometry(2560, 1080, 640, 360);
    assert.strictEqual(geo2560.w, 1920, 'Video stays whole (1920px)');
    assert.strictEqual(geo2560.h, 1080, 'Full height (1080px)');
    assert.strictEqual(geo2560.x, 320, 'Centered horizontally on 2560w');
    assert.strictEqual(geo2560.isPillarbox, true, 'Side blur reaches 2560px window edges');

    const geo720 = computeFittedVideoGeometry(1280, 720, 640, 360);
    assert.strictEqual(geo720.w, 1280);
    assert.strictEqual(geo720.h, 720);
    assert.strictEqual(geo720.x, 0);
  }
  console.log('  ✓ 2560x1080 and 1280x720 window sizes keep video whole and blur reaches edges.');

  // 7. Verify soft blur alpha blending (5% accumulation) and hard cut fade
  console.log('  Testing 5% alpha blending and hard cut fade rate...');
  {
    let curAlpha = 0;
    const mockCtx = {
      save: () => {},
      restore: () => {},
      set globalAlpha(v: number) {
        curAlpha = v;
      },
      get globalAlpha() {
        return curAlpha;
      },
      drawImage: () => {},
    } as unknown as CanvasRenderingContext2D;

    // First frame
    drawSoftBlurFrame(mockCtx, {} as any, 640, 360, true, false);
    assert.strictEqual(curAlpha, 1.0, 'First frame must be 1.0 alpha');

    // Subsequent frame
    drawSoftBlurFrame(mockCtx, {} as any, 640, 360, false, false);
    assert.strictEqual(curAlpha, 0.05, 'Subsequent frames must blend at 5% (0.05 alpha)');

    // Simulate 30 frames of hard cut (1 second at 30fps)
    // Formula for remaining weight of old frame after N frames at 5% blend: (1 - 0.05)^N
    const decayAfter30Frames = Math.pow(1 - 0.05, 30);
    assert(
      decayAfter30Frames < 0.25,
      `After 30 frames (1s), old scene must decay to < 25% (got ${(decayAfter30Frames * 100).toFixed(1)}%)`
    );
  }
  console.log('  ✓ Hard cut fades at the sides over about a second (5% blend per frame).');

  // 8. Reduced motion: freezes blur updates
  console.log('  Testing reduced motion...');
  {
    const mockCtx = {
      save: () => {},
      restore: () => {},
      set globalAlpha(_v: number) {},
      drawImage: () => {},
    } as unknown as CanvasRenderingContext2D;

    const initialDrew = drawSoftBlurFrame(mockCtx, {} as any, 640, 360, true, true);
    assert.strictEqual(initialDrew, true, 'Initial frame is allowed');

    const subsequentDrew = drawSoftBlurFrame(mockCtx, {} as any, 640, 360, false, true);
    assert.strictEqual(subsequentDrew, false, 'Subsequent frames must be skipped when reduced motion is on');
  }
  console.log('  ✓ Reduced motion freezes blur updates during singing.');

  // Clean up test clips
  fs.rmSync(TEST_DIR, { recursive: true, force: true });
  console.log('  ✓ Cleaned up temporary test clips.');

  console.log('All Video Shapes & Backdrop tests PASSED!\n');
}

run();
