// Films the real interface with made-up music: the loop and the still at the top of the README.
//   node loop.mjs [UI FOLDER] [OUTPUT FOLDER]
// Time only moves when this script says so, so the film is smooth and plays out the same on every run.
import { chromium } from 'playwright-core';
import sharp from 'sharp';
import { createServer } from 'node:http';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { extname, join, basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { songs, library, me } from './songs.mjs';
import { backend, settle } from './stage.mjs';
import { animate } from './webp.mjs';

const here = p => fileURLToPath(new URL(p, import.meta.url));
const [ui = here('../ui'), out = here('../assets')] = process.argv.slice(2);
const WINDOW = { width: 1280, height: 800 }, SIZE = { width: 1200, height: 750 }, ROUND = 7.5;
const STEP = 40, LAP = 14, FRAMES = LAP * 1000 / STEP, METEOR = 9.9, HANDS = 3;
const uri = name => songs.find(s => s.name === name).uri;
const row = name => `#tracks [data-uri="${uri(name)}"]`;
const HOME = '.entry[title="last tram home"]', FIRST = 'Moon on the Slipway', SECOND = 'Nine Lit Windows';

const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.webp': 'image/webp', '.woff2': 'font/woff2' };
const server = createServer((ask, give) => {
  const name = basename(new URL(ask.url, 'http://x').pathname) || 'index.html';
  try { const file = readFileSync(join(ui, name)); give.writeHead(200, { 'content-type': types[extname(name)] ?? 'text/plain' }).end(file); } catch { give.writeHead(404).end(); }
}).listen(0, '127.0.0.1');
await new Promise(ok => server.once('listening', ok));

// One window with its own clock, pointer and hand. `see(hand, frame)` is called at every step.
async function open(browser, scale, see) {
  const page = await (await browser.newContext({ viewport: WINDOW, deviceScaleFactor: scale })).newPage();
  page.on('pageerror', e => { throw e; });
  // The clock stands still before the page loads, or its timers would start at a different moment on every run.
  await page.clock.install({ time: 0 });
  await page.clock.pauseAt(1);
  await page.addInitScript(backend, { songs, library, me, first: songs.findIndex(s => s.name === FIRST) });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.clock.runFor(1000);
  // A text cursor that blinks on its own clock would differ from run to run.
  await page.addStyleTag({ content: 'input{caret-animation:manual}' });
  const cdp = await page.context().newCDPSession(page);
  // The browser's own animation clock stops too. On a busy computer a short press would be over before `settle` sees it.
  await cdp.send('Animation.enable');
  await cdp.send('Animation.setPlaybackRate', { playbackRate: 0 });
  const hand = {
    page, frame: 0, clock: 0, x: 700, y: 300, pointer: true,
    shot: async () => Buffer.from((await cdp.send('Page.captureScreenshot', { format: 'png', optimizeForSpeed: true })).data, 'base64'),
    async tick() {
      const t = hand.frame % FRAMES * STEP / 1000;
      // The browser hands the pointer over when it likes, so this waits until the page has it. Else a highlight comes late.
      await page.mouse.move(hand.x, hand.y);
      while (!await page.evaluate(p => sees(p), { x: hand.x, y: hand.y }));
      await page.evaluate(settle, { t, lap: LAP, clock: hand.clock, pointer: hand.pointer && { x: hand.x, y: hand.y }, meteor: METEOR });
      await see?.(hand, hand.frame);
      await page.clock.runFor(STEP); hand.clock += STEP; hand.frame++;
    },
    async rest(seconds) { for (let n = Math.round(seconds * 1000 / STEP); n > 0; n--) await hand.tick(); },
    // Goes to a point inside an element the way a hand does: quick start, soft landing, slightly curved.
    async go(target, [fx, fy]) {
      const b = await page.locator(target).first().boundingBox(), from = { x: hand.x, y: hand.y };
      const dx = b.x + b.width * fx - from.x, dy = b.y + b.height * fy - from.y, far = Math.hypot(dx, dy);
      const n = Math.round((380 + far * .62) / STEP);
      for (let i = 1; i <= n; i++) {
        const u = (i / n) ** .86, k = u * u * u * (10 - 15 * u + 6 * u * u), bend = Math.sin(Math.PI * k) * .05;
        hand.x = from.x + dx * k - dy * bend; hand.y = from.y + dy * k + dx * bend;
        await hand.tick();
      }
    },
    async click() { await hand.rest(.12); await page.mouse.down(); await hand.rest(.12); await page.mouse.up(); },
    async type(text) { for (const c of text) { await page.keyboard.type(c); await hand.rest(.16); } },
  };
  return hand;
}

// The film. It ends as it began: the same list, the same song, the pointer in the same place.
async function lap(h) {
  const end = h.frame + FRAMES;
  await h.page.evaluate(() => forgetHearts());
  await h.rest(.7);
  await h.go(row(SECOND), [.3, .6]); await h.click(); await h.rest(.9);
  await h.go('#right [data-act=like]', [.66, .74]); await h.click(); await h.rest(.7);
  await h.go('.search', [.3, .6]); await h.click(); await h.rest(.2); await h.type('moon'); await h.rest(.8);
  await h.go(row(FIRST), [.3, .6]); await h.click(); await h.rest(.6);
  await h.go('#expand', [.7, .74]); await h.click(); await h.rest(1.9); await h.click(); await h.rest(.3);
  await h.go(HOME, [.55, .6]); await h.click();
  const left = end - h.frame;
  if (left < 10) throw new Error(`the lap is ${10 - left} pictures too long`);
  await h.rest(left * STEP / 1000);
}

// One quiet moment for where a film can't play: a song is on, its heart is set, the pointer is out of the way.
async function still(browser) {
  const h = await open(browser, 2.5);
  await h.page.locator(HOME).click(); await h.rest(.4);
  await h.page.locator(row(SECOND)).click(); await h.rest(.4);
  await h.page.locator('#right [data-act=like]').click();
  Object.assign(h, { x: 640, y: 5, pointer: false }); await h.rest(4);
  const mask = corners(1600, 1000, 10);
  await sharp(await h.shot()).resize(1600, 1000).ensureAlpha().composite([{ input: mask, blend: 'dest-in' }]).webp({ quality: 90, smartSubsample: true, effort: 6 }).toFile(join(out, 'still.webp'));
}

const corners = (w, h, r) => Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect width="${w}" height="${h}" rx="${r}"/></svg>`);
mkdirSync(out, { recursive: true });
const raw = mkdtempSync(join(tmpdir(), 'loop-')), file = n => join(raw, n + '.png');
const shrink = png => sharp(png).resize(SIZE.width, SIZE.height);
const browser = await chromium.launch();
try {
  // Three windows play the same film and share the pictures. The first lap is not filmed: it leads up to where the film begins.
  await Promise.all([still(browser), ...Array.from({ length: HANDS }, async (_, who) => {
    const h = await open(browser, 1.875, async (h, n) => { if (n >= FRAMES && (n - FRAMES) % HANDS === who) await shrink(await h.shot()).png({ compressionLevel: 3 }).toFile(file(n - FRAMES)); });
    await h.page.locator(HOME).click(); h.frame = 0;
    await h.go(HOME, [.55, .6]); h.frame = 0;
    await lap(h); await lap(h);
    if (FRAMES % HANDS === who) await h.tick();
  })]);
  const first = await sharp(file(0)).raw().toBuffer(), after = await sharp(file(FRAMES)).raw().toBuffer();
  console.log('seam: the picture after the last one differs from the first by at most', first.reduce((most, v, i) => Math.max(most, Math.abs(v - after[i])), 0), 'of 255');

  const mask = corners(SIZE.width, SIZE.height, ROUND);
  async function* pictures() { for (let n = 0; n < FRAMES; n++) yield sharp(file(n)).ensureAlpha().composite([{ input: mask, blend: 'dest-in' }]).raw().toBuffer(); }
  const loop = await animate(pictures(), { ...SIZE, ms: STEP, quality: 90, slack: [44, 2] });
  writeFileSync(join(out, 'loop.webp'), loop);
  console.log(`loop.webp: ${(loop.length / 1e6).toFixed(2)} MB, ${LAP} s, ${1000 / STEP} pictures a second`);
} finally {
  await browser.close(); server.close();
  rmSync(raw, { recursive: true });
}
