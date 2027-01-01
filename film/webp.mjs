// A small encoder for a calm screen: each picture only redraws the 16 by 16 squares that no longer look right.
// The usual tools compare a picture with the one before it, so a slow sky never counts as changed and then jumps.
import sharp from 'sharp';

const SIDE = 16, RIM = 2;
const u24 = n => [n & 255, n >> 8 & 255, n >> 16 & 255];
function chunk(name, ...parts) {
  const body = Buffer.concat(parts.map(p => Buffer.from(p))), size = Buffer.alloc(4);
  size.writeUInt32LE(body.length);
  return Buffer.concat([Buffer.from(name), size, body, Buffer.alloc(body.length & 1)]);
}
// The picture itself out of a finished one-picture file, without the wrapping.
function bare(file) {
  const kept = [];
  for (let at = 12; at < file.length;) {
    const end = at + 8 + file.readUInt32LE(at + 4), next = end + (end & 1);
    if (['ALPH', 'VP8 ', 'VP8L'].includes(file.toString('latin1', at, at + 4))) kept.push(file.subarray(at, next));
    at = next;
  }
  return Buffer.concat(kept);
}

// `pictures` gives raw rgba. `slack` is how far a colour may be off: in one spot, and on average over a square.
export async function animate(pictures, { width, height, ms, quality, slack: [spot, average] }) {
  const shown = Buffer.alloc(width * height * 4), frames = [];
  for await (const now of pictures) {
    const dirty = [];
    for (let y = 0; y < height; y += SIDE) for (let x = 0; x < width; x += SIDE) {
      let worst = 0, n = 0; const off = [0, 0, 0];
      for (let j = y; j < Math.min(y + SIDE, height); j++) for (let i = x, p = (j * width + x) * 4; i < Math.min(x + SIDE, width); i++, p += 4, n++)
        for (let c = 0; c < 3; c++) { const d = now[p + c] - shown[p + c]; off[c] += d; if (d > worst) worst = d; else if (-d > worst) worst = -d; }
      if (!frames.length || worst > spot || Math.max(...off.map(Math.abs)) > average * n) dirty.push([x, y]);
    }
    if (!dirty.length) { frames.at(-1).ms += ms; continue; }
    const left = Math.max(0, Math.min(...dirty.map(d => d[0])) - SIDE), top = Math.max(0, Math.min(...dirty.map(d => d[1])) - SIDE);
    const w = Math.min(width, Math.max(...dirty.map(d => d[0])) + 2 * SIDE) - left, h = Math.min(height, Math.max(...dirty.map(d => d[1])) + 2 * SIDE) - top;
    // The rest of the cut-out is see-through but keeps its true colours, and each square brings a thin rim of what is
    // around it. Without that the encoder mixes in something else there and the squares get edges.
    const part = Buffer.alloc(w * h * 4);
    for (let j = 0; j < h; j++) now.copy(part, j * w * 4, ((top + j) * width + left) * 4, ((top + j) * width + left + w) * 4);
    for (let p = 3; p < part.length; p += 4) part[p] = 0;
    for (const [x, y] of dirty) for (let j = Math.max(0, y - RIM); j < Math.min(y + SIDE + RIM, height); j++) for (let i = Math.max(0, x - RIM); i < Math.min(x + SIDE + RIM, width); i++) {
      const a = (j * width + i) * 4;
      now.copy(shown, a, a, a + 4); part[((j - top) * w + i - left) * 4 + 3] = now[a + 3];
    }
    // The soft edge of the round corners is drawn once; drawing it again on top would harden it.
    if (frames.length) for (let p = 3; p < part.length; p += 4) if (part[p] < 255) part[p] = 0;
    const data = sharp(part, { raw: { width: w, height: h, channels: 4 } }).webp({ quality, alphaQuality: 100, smartSubsample: true, effort: 5 }).toBuffer();
    frames.push({ left, top, w, h, ms, data });
    await frames.at(-6)?.data;   // a few are packed at the same time, never all of them
  }
  const body = [];
  for (const f of frames) body.push(chunk('ANMF', u24(f.left / 2), u24(f.top / 2), u24(f.w - 1), u24(f.h - 1), u24(f.ms), [0], bare(await f.data)));
  const all = Buffer.concat([Buffer.from('WEBP'), chunk('VP8X', [0x12, 0, 0, 0], u24(width - 1), u24(height - 1)), chunk('ANIM', [0, 0, 0, 0, 0, 0]), ...body]);
  const size = Buffer.alloc(4); size.writeUInt32LE(all.length);
  return Buffer.concat([Buffer.from('RIFF'), size, all]);
}
