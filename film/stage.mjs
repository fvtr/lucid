// What the film needs inside the page. Both functions run there, next to the real interface.

// Stands in for the Rust side: gets what the page asks for and answers through window.lucid.
export function backend({ songs, library, me, first }) {
  const tell = (message, ms = 60) => setTimeout(() => window.lucid(structuredClone(message)), ms);
  const lists = Object.values(library).flat(), liked = new Set(), heard = [];
  const clean = Object.fromEntries(Object.entries(library).map(([k, all]) => [k, all.map(({ list, ...g }) => g)]));
  const has = (text, q) => text.toLowerCase().includes(q);
  let now = null, queue = [], playing = true, from = 0, since = 0, volume = 62, shuffle = false, repeat = 'off';
  const position = () => from + (playing ? performance.now() - since : 0);
  const player = () => tell({ type: 'player', trouble: '', player: { logged_in: true, playing, track: now, position_ms: position(), volume, shuffle, repeat, queue: queue.slice(0, 10) } });
  const move = ms => { from = ms; since = performance.now(); };
  const start = (song, rest) => { if (now) heard.push(now); now = song; queue = rest; playing = true; move(0); player(); };
  const engine = {
    play: () => { move(position()); playing = true; }, pause: () => { move(position()); playing = false; }, seek: c => move(c.position_ms),
    skip_next: () => queue.length && start(queue[0], queue.slice(1)), skip_prev: () => heard.length && start(heard.pop(), [now, ...queue]),
    set_volume: c => volume = c.volume, set_shuffle: c => shuffle = c.enabled, add_to_queue: c => queue.push(songs.find(s => s.uri === c.uri)),
    set_repeat_context: c => repeat = c.enabled ? 'context' : 'off', set_repeat_track: c => c.enabled && (repeat = 'track'),
  };
  const answers = {
    ready() { tell({ type: 'account', state: 'ok', me }); tell({ type: 'library', library: clean }); start(songs[first], songs.slice(first + 1, first + 11)); },
    library: () => tell({ type: 'library', library: clean }),
    tracks: m => tell({ type: 'tracks', key: m.key, first: true, done: true, songs: m.kind === 'Liked' ? songs.filter(s => liked.has(s.uri)) : lists.find(g => g.key === m.key).list }),
    search(m) { const q = m.key.slice(7).toLowerCase(); tell({ type: 'tracks', key: m.key, first: true, done: true, songs: songs.filter(s => [s.name, s.artists, s.album].some(t => has(t, q))).sort((a, b) => has(b.name, q) - has(a.name, q)) }, 160); },
    play(m) { const list = lists.find(g => g.key === m.context)?.list ?? m.uris.map(u => songs.find(s => s.uri === u)), i = Math.max(0, list.findIndex(s => s.uri === m.track)); start(list[i], list.slice(i + 1)); },
    like: m => liked[m.on ? 'add' : 'delete'](m.uri), liked: m => tell({ type: 'liked', uri: m.uri, on: liked.has(m.uri) }),
    engine: m => { engine[m.command.command]?.(m.command); player(); },
  };
  window.ipc = { postMessage: text => { const m = JSON.parse(text); answers[m.do]?.(m); } };
  window.forgetHearts = () => liked.clear();
  let at = { x: -9, y: -9 };
  addEventListener('pointermove', e => at = { x: e.clientX, y: e.clientY }, true);
  window.sees = ({ x, y }) => Math.hypot(at.x - x, at.y - y) < 1;
}

// Puts every animation where it belongs at `t` seconds of the lap, and waits until all pictures are there.
export async function settle({ t, lap, clock, pointer, meteor }) {
  // The sky drifts at its own pace, out and back, so the last picture of the lap meets the first.
  const drift = 3000 + lap * 250 * (1 - Math.cos(2 * Math.PI * t / lap));
  for (const a of document.getAnimations()) {
    if (a.playState !== 'paused') a.pause();
    if (a instanceof CSSTransition) {
      a.born ??= clock;
      if (clock - a.born >= a.effect.getComputedTiming().endTime) a.finish(); else a.currentTime = clock - a.born;
    } else if (a.animationName === 'level') {
      // The little bars swing a whole number of times in a lap.
      const swing = 2 * a.effect.getTiming().duration / 1000;
      a.currentTime = t * 1000 * swing * Math.round(lap / swing) / lap;
    } else a.currentTime = a.animationName === 'shoot' ? (18 - meteor + t) * 1000 : drift;
  }
  let arrow = document.getElementById('arrow');
  if (!arrow) {
    document.documentElement.insertAdjacentHTML('beforeend', '<svg id="arrow" viewBox="0 0 26 32" style="position:fixed;width:31px;height:38px;left:0;top:0;z-index:99;pointer-events:none;overflow:visible;filter:drop-shadow(0 1.500px 2px #0007)"><path d="M1 1v21.500l5-4.700 3.300 7.700 3.900-1.700-3.300-7.500h6.900z" fill="#fff" stroke="#111" stroke-width="1.300" stroke-linejoin="round"/></svg>');
    arrow = document.getElementById('arrow');
  }
  arrow.style.display = pointer ? '' : 'none';
  if (pointer) arrow.style.transform = `translate(${pointer.x - 1}px,${pointer.y - 1}px)`;
  await Promise.all([document.fonts.ready, ...[...document.images].map(i => i.decode().catch(() => {}))]);
}
