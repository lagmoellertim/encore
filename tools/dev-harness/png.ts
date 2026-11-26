import * as zlib from 'node:zlib';

const SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

function chunk(type: string, data: Buffer): Buffer {
  const body = Buffer.concat([Buffer.from(type, 'latin1'), data]);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(zlib.crc32(body));
  return Buffer.concat([length, body, crc]);
}

/** Encodes tightly packed 8-bit RGB pixels. */
export function encodePng(width: number, height: number, rgb: Buffer): Buffer {
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) {
    rgb.copy(raw, y * (width * 3 + 1) + 1, y * width * 3, (y + 1) * width * 3);
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8; // bit depth
  header[9] = 2; // RGB
  return Buffer.concat([
    SIGNATURE,
    chunk('IHDR', header),
    chunk('IDAT', zlib.deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** Decodes the 8-bit, non-interlaced RGB or RGBA PNGs that WebDriver screenshots are, dropping alpha. */
function decodePng(png: Buffer): { width: number; height: number; rgb: Buffer } {
  let width = 0;
  let height = 0;
  let channels = 0;
  const idat: Buffer[] = [];
  for (let at = 8; at < png.length;) {
    const length = png.readUInt32BE(at);
    const type = png.toString('latin1', at + 4, at + 8);
    const data = png.subarray(at + 8, at + 8 + length);
    if (type === 'IHDR') {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      if (data[8] !== 8 || data[12] !== 0 || (data[9] !== 2 && data[9] !== 6))
        throw new Error('Unsupported PNG format');
      channels = data[9] === 6 ? 4 : 3;
    } else if (type === 'IDAT') {
      idat.push(data);
    }
    at += length + 12;
  }

  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const rgb = Buffer.alloc(width * height * 3);
  let previous = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const start = y * (stride + 1);
    const filter = raw[start];
    const row = Buffer.from(raw.subarray(start + 1, start + 1 + stride));
    for (let i = 0; i < stride; i++) {
      const left = i >= channels ? row[i - channels] : 0;
      const up = previous[i];
      const upLeft = i >= channels ? previous[i - channels] : 0;
      let predictor = 0;
      if (filter === 1) predictor = left;
      else if (filter === 2) predictor = up;
      else if (filter === 3) predictor = (left + up) >> 1;
      else if (filter === 4) {
        const p = left + up - upLeft;
        const pa = Math.abs(p - left);
        const pb = Math.abs(p - up);
        const pc = Math.abs(p - upLeft);
        predictor = pa <= pb && pa <= pc ? left : pb <= pc ? up : upLeft;
      }
      row[i] = (row[i] + predictor) & 0xff;
    }
    for (let x = 0; x < width; x++) {
      const from = x * channels;
      const to = (y * width + x) * 3;
      rgb[to] = row[from];
      rgb[to + 1] = row[from + 1];
      rgb[to + 2] = row[from + 2];
    }
    previous = row;
  }
  return { width, height, rgb };
}

/** Shrinks a PNG by a whole-number factor so its width is at most maxWidth, averaging pixels. */
export function shrinkPng(png: Buffer, maxWidth: number): Buffer {
  const { width, height, rgb } = decodePng(png);
  const factor = Math.ceil(width / maxWidth);
  if (factor <= 1) return png;
  const outWidth = Math.floor(width / factor);
  const outHeight = Math.floor(height / factor);
  const out = Buffer.alloc(outWidth * outHeight * 3);
  const samples = factor * factor;
  for (let y = 0; y < outHeight; y++) {
    for (let x = 0; x < outWidth; x++) {
      for (let c = 0; c < 3; c++) {
        let sum = 0;
        for (let sy = 0; sy < factor; sy++) {
          for (let sx = 0; sx < factor; sx++) {
            sum += rgb[((y * factor + sy) * width + x * factor + sx) * 3 + c];
          }
        }
        out[(y * outWidth + x) * 3 + c] = Math.round(sum / samples);
      }
    }
  }
  return encodePng(outWidth, outHeight, out);
}

/** Scales RGB pixels to the given size, sampling the nearest source pixel. */
function resizeRgb(src: { width: number; height: number; rgb: Buffer }, width: number, height: number): Buffer {
  const out = Buffer.alloc(width * height * 3);
  for (let y = 0; y < height; y++) {
    const sy = Math.min(src.height - 1, Math.floor(((y + 0.5) * src.height) / height));
    for (let x = 0; x < width; x++) {
      const sx = Math.min(src.width - 1, Math.floor(((x + 0.5) * src.width) / width));
      src.rgb.copy(out, (y * width + x) * 3, (sy * src.width + sx) * 3, (sy * src.width + sx) * 3 + 3);
    }
  }
  return out;
}

/** Puts two PNGs in one image, one above the other with a white line between, both at this width. */
export function stackPngs(top: Buffer, bottom: Buffer, width: number): Buffer {
  const a = decodePng(top);
  const b = decodePng(bottom);
  const aHeight = Math.round((a.height * width) / a.width);
  const bHeight = Math.round((b.height * width) / b.width);
  const gap = Buffer.alloc(width * 6 * 3, 255);
  const rgb = Buffer.concat([resizeRgb(a, width, aHeight), gap, resizeRgb(b, width, bHeight)]);
  return encodePng(width, aHeight + 6 + bHeight, rgb);
}
