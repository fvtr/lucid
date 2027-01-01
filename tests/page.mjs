// Plays Rust's part for lucid's page and walks through the setup.   node tests/page.mjs [folder for pictures]
// Needs playwright: npm install --no-save playwright && npx playwright install chromium
import { chromium } from 'playwright';
import { readFile, mkdir } from 'node:fs/promises';
import { extname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const ui = fileURLToPath(new URL('../ui/', import.meta.url)), out = process.argv[2];
if (out) await mkdir(out, { recursive: true });
const types = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.webp': 'image/webp', '.woff2': 'font/woff2' };
const browser = await chromium.launch();
let bad = 0;
const check = (what, ok, more = '') => { if (!ok) bad++; console.log((ok ? 'ok   ' : 'FAIL ') + what + (ok ? '' : '  ' + JSON.stringify(more))); };

async function page(w, h, query = '') {
  const context = await browser.newContext({ viewport: { width: w, height: h }, permissions: ['clipboard-read', 'clipboard-write'] });
  const p = await context.newPage(), errors = [];
  p.on('pageerror', e => errors.push(String(e))); p.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  await context.route('http://lucid.localhost/**', async r => {
    const path = new URL(r.request().url()).pathname, name = path === '/' ? 'index.html' : path.slice(1);
    await r.fulfill({ contentType: types[extname(name)] || 'text/plain', body: await readFile(ui + name) });
  });
  await p.addInitScript(() => { window.sent = []; window.ipc = { postMessage: m => window.sent.push(JSON.parse(m)) }; });
  await p.goto('http://lucid.localhost/' + query);
  await p.evaluate(() => document.fonts.ready);
  const player = (more = {}, top = {}) => ({ type: 'player', trouble: '', starting: false, no_key: false, player: { logged_in: false, playing: false, track: { uri: '', name: '', artists: '', album: '', cover: '', duration_ms: 0 }, position_ms: 0, volume: 50, shuffle: false, repeat: 'off', queue: [], ...more }, ...top });
  return { p, errors, context, say: m => p.evaluate(m => window.lucid(m), m), player, sent: () => p.evaluate(() => window.sent.splice(0)), shot: async n => { if (out) await p.screenshot({ path: join(out, n + '.png') }); } };
}
const REDIRECT = 'http://127.0.0.1:8898/login', ID = '0123456789abcdef0123456789abcdef';
const text = (p, q) => p.locator(q).innerText();

async function first(w, h, name) {
  const t = await page(w, h), { p } = t;
  await t.sent();
  await t.say(t.player({}, { starting: true }));
  check(name + ' nothing opens before Rust has said what is missing', !(await p.locator('#modal').evaluate(m => m.open)));
  await t.say({ type: 'setup', client: null, redirect: REDIRECT });
  await t.say({ type: 'account', state: 'none' });
  check(name + ' opens by itself', await p.locator('#modal').evaluate(m => m.open));
  check(name + ' the cursor is in the first field', await p.evaluate(() => document.activeElement.id) === 'clientId');
  check(name + ' engine still starting', (await text(p, '#sound .state')) === 'Starting the engine…');
  await t.say(t.player({}, { no_key: true }));
  check(name + ' asks for the key', await p.locator('#apiKey').isVisible());
  await t.shot(name + '-1-empty');
  const fits = await p.evaluate(() => { const m = document.querySelector('#modal'), r = m.getBoundingClientRect(); return { in: r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight, wide: m.scrollWidth <= m.clientWidth, over: [...m.querySelectorAll('*')].filter(e => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== 'inline' && !e.closest('svg') && e.tagName !== 'INPUT').map(e => e.tagName + '.' + e.className) }; });
  check(name + ' fits the window', fits.in && fits.wide && !fits.over.length, fits);
  // The three links say only which page.
  await p.click('[data-act=dashboard]'); await p.click('[data-act=soloist]'); await p.click('[data-act=privacy]');
  let sent = await t.sent();
  check(name + ' links', JSON.stringify(sent.map(s => [s.do, s.what])) === '[["open","dashboard"],["open","soloist"],["open","privacy"]]', sent);
  await p.click('[data-act=copy]'); await p.waitForFunction(() => document.querySelector('#toast').textContent === 'Copied');
  check(name + ' copies the address', await p.evaluate(() => navigator.clipboard.readText()) === REDIRECT);
  // Empty fields send nothing.
  await p.click('#library .action'); await p.click('#sound .action');
  check(name + ' empty fields send nothing', !(await t.sent()).length);
  // Typing while Rust keeps talking loses nothing.
  await p.click('#clientId'); await p.keyboard.type(ID.slice(0, 16)); await t.say(t.player({}, { no_key: true })); await t.say({ type: 'setup', client: null, redirect: REDIRECT }); await p.keyboard.type(ID.slice(16));
  check(name + ' typing is left alone', await p.inputValue('#clientId') === ID, await p.inputValue('#clientId'));
  await p.keyboard.press('Enter');
  sent = await t.sent();
  check(name + ' sends the Client ID', JSON.stringify(sent) === JSON.stringify([{ do: 'client', id: ID }]), sent);
  await t.say({ type: 'setup', client: ID, redirect: REDIRECT });
  check(name + ' says what to do meanwhile', (await text(p, '#library .state')).startsWith('Finish signing in in your browser.'));
  await p.fill('#apiKey', 'made-up-key_123'); await p.click('#sound .action');
  sent = await t.sent();
  check(name + ' sends the key', JSON.stringify(sent) === JSON.stringify([{ do: 'key', key: 'made-up-key_123' }]), sent);
  check(name + ' forgets the key', await p.inputValue('#apiKey') === '' && !(await p.content()).includes('made-up-key'));
  check(name + ' the key field hides what is typed', await p.getAttribute('#apiKey', 'type') === 'password');
  await t.say(t.player({}, { starting: true, trouble: 'Downloading Spotify’s engine…' }));
  await t.shot(name + '-2-downloading');
  check(name + ' shows the download', (await text(p, '#sound .state')).includes('Downloading'));
  await t.say({ type: 'account', state: 'ok', me: { id: 'u', name: 'Somebody', image: '' } });
  check(name + ' connected', (await text(p, '#library .state')).startsWith('Connected as Somebody.'));
  await t.say(t.player());
  check(name + ' key done', (await text(p, '#sound .state')).startsWith('The engine has its key.'));
  check(name + ' the last step is open', await p.locator('#device .todo').isVisible());
  await t.shot(name + '-3-almost');
  await t.say(t.player({ logged_in: true }));
  check(name + ' all done', await p.locator('#setup .step.done').count() === 3);
  await t.shot(name + '-4-done');
  await p.click('#sound [data-act=redo]');
  check(name + ' the key can be changed', await p.locator('#apiKey').isVisible() && await p.evaluate(() => document.activeElement.id) === 'apiKey');
  await p.keyboard.press('Escape');
  await t.say({ type: 'setup', client: null, redirect: REDIRECT }); await t.say(t.player({}, { no_key: true }));
  check(name + ' closed means closed', !(await p.locator('#modal').evaluate(m => m.open)));
  await t.shot(name + '-5-behind');
  // Asking again is one click away in both places.
  await p.evaluate(() => window.lucid({ type: 'account', state: 'none' }));
  check(name + ' no script errors', !t.errors.length, t.errors);
  await t.context.close();
}

/** A new PC in its real order: the engine says that it has no key before Rust has sent the address to copy. */
async function fresh() {
  for (const how of ['by itself', 'by hand']) {
    const t = await page(1280, 800), { p } = t;
    await t.say(t.player({}, { no_key: true }));
    check('fresh: waits for the address', !(await p.locator('#modal').evaluate(m => m.open)));
    if (how === 'by hand') await p.click('#queue [data-act=setup]');
    await t.say({ type: 'setup', client: null, redirect: REDIRECT });
    check('fresh: opened ' + how + ', it shows the address', await text(p, '.address code') === REDIRECT, await text(p, '.address code'));
    // Whether a key is right only shows when somebody pairs.
    await t.say(t.player()); await t.say(t.player({}, { trouble: 'Spotify turned the sign-in down. Make sure the API key is right.' }));
    check('fresh: opened ' + how + ', a refused key can be changed', (await text(p, '#sound .state')).startsWith('Spotify turned the sign-in down.') && await p.locator('#sound [data-act=redo]').isVisible() && !(await p.locator('#sound.done').count()));
    await t.shot('fresh-refused');
    check('fresh: no script errors', !t.errors.length, t.errors);
    await t.context.close();
  }
}

/** What an installed copy sees: nothing of all this. */
async function installed() {
  const t = await page(1600, 1000), { p } = t;
  await t.sent();
  await t.say(t.player({}, { starting: true }));
  await t.say({ type: 'setup', client: ID, redirect: REDIRECT });
  await t.say({ type: 'account', state: 'ok', me: { id: 'u', name: 'Somebody', image: '' } });
  await t.say(t.player({}, { starting: true, trouble: 'Updating Spotify’s engine…' }));
  await t.say(t.player({ logged_in: true, playing: true, track: { uri: 'spotify:track:abc', name: 'Low Orbit', artists: 'Velvet Antenna', album: 'x', cover: '', duration_ms: 200000 } }));
  check('installed: no setup', !(await p.locator('#modal').evaluate(m => m.open)));
  check('installed: no set up button', !(await p.locator('#queue [data-act=setup]').count()));
  await p.click('[data-act=settings]'); await t.shot('installed-settings');
  await t.sent();
  await p.click('[data-act=disconnect]');
  check('disconnect is sent', JSON.stringify(await t.sent()) === '[{"do":"disconnect"}]');
  await t.say({ type: 'account', state: 'none' });
  check('disconnected: offers to connect', await p.locator('#libraryItems [data-act=signin]').isVisible());
  await p.click('#libraryItems [data-act=signin]');
  check('connect goes straight to the browser', JSON.stringify(await t.sent()) === '[{"do":"signin"}]');
  await t.say({ type: 'tracks', key: 'liked', first: true, done: true, songs: [{ uri: 'spotify:track:abc', name: 'Low Orbit', artists: 'Velvet Antenna', album: 'x', album_uri: '', cover: '', art: '', duration_ms: 200000 }] });
  await p.click('.song', { button: 'right' }); await t.shot('installed-menu');
  await p.click('#menu button:has-text("Open in Spotify")');
  check('open in Spotify', JSON.stringify(await t.sent()) === '[{"do":"open","what":"song","uri":"spotify:track:abc"}]');
  await p.click('footer [data-act=info]'); await t.shot('installed-details'); await p.click('[data-act=openSong]');
  check('open in Spotify from the details', JSON.stringify(await t.sent()) === '[{"do":"open","what":"song","uri":"spotify:track:abc"}]');
  await p.keyboard.press('Escape');
  check('installed: no script errors', !t.errors.length, t.errors);
  await t.context.close();
}

/** Closed without codes: both panels still lead back to the setup. */
async function later() {
  const t = await page(1280, 800), { p } = t;
  await t.say({ type: 'setup', client: null, redirect: REDIRECT }); await t.say({ type: 'account', state: 'none' }); await t.say(t.player({}, { no_key: true }));
  await p.keyboard.press('Escape'); await t.shot('later-closed');
  for (const q of ['#libraryItems [data-act=signin]', '#queue [data-act=setup]']) { await p.click(q); check('later: ' + q, await p.locator('#setup').isVisible()); await p.keyboard.press('Escape'); }
  await p.click('[data-act=settings]'); await p.click('#modal [data-act=setup]'); check('later: from the settings', await p.locator('#setup').isVisible());
  await p.keyboard.press('Escape');
  await t.say(t.player()); check('later: paired hint', (await text(p, '#queue')).includes('open Devices and pick lucid'));
  await t.shot('later-pair');
  check('later: no script errors', !t.errors.length, t.errors);
  await t.context.close();
}
async function demo() { const t = await page(1280, 800, '?demo'); await t.shot('demo'); check('demo: no dialog, no errors', !t.errors.length && !(await t.p.locator('#modal').evaluate(m => m.open)), t.errors); await t.context.close(); }

await Promise.all([first(1600, 1000, 'wide'), first(760, 520, 'small'), fresh(), installed(), later(), demo()]);
await browser.close();
console.log(bad ? bad + ' FAILED' : 'all good');
process.exitCode = bad ? 1 : 0;
