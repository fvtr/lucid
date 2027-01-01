// The made-up music in the film. Every name is invented and every cover is drawn here.
const fade = (id, ...stops) => `<linearGradient id="${id}" x2="0" y2="1">${stops.map(([at, c]) => `<stop offset="${at}" stop-color="${c}"/>`).join('')}</linearGradient>`;
const sheet = fill => `<rect width="100" height="100" fill="${fill}"/>`;
const range = (n, draw) => Array.from({ length: n }, (_, i) => draw(i)).join('');
const wave = (y, high, long, shift) => 'M0 ' + y + range(51, i => `L${i * 2} ${(y + high * Math.sin(i * 2 / long + shift)).toFixed(2)}`);

// Each drawing is 100 by 100. `#a`, `#b` and `#c` are its own gradients.
const drawings = {
  ferry: fade('a', [0, '#17133f'], [.38, '#553a8c'], [.63, '#eba0ac']) + fade('b', [0, '#fff3df'], [1, '#ffc2b0']) + fade('c', [0, '#6a4a92'], [.5, '#2a2057'], [1, '#100d2b']) +
    sheet('url(#a)') + [[12, 14], [24, 30], [83, 11], [90, 33], [70, 20], [38, 9]].map(([x, y]) => `<circle cx="${x}" cy="${y}" r=".5" fill="#fff" opacity=".8"/>`).join('') +
    '<circle cx="55" cy="44" r="21" fill="url(#b)"/><rect y="63" width="100" height="38" fill="url(#c)"/>' +
    range(9, i => `<rect x="${55 - 20 + i * 1.7 + (i % 2) * 3}" y="${65 + i * 3.4}" width="${38 - i * 3.6}" height="1.3" rx=".65" fill="#ffd2bd" opacity="${.95 - i * .09}"/>`) +
    '<path d="M13 60h22l-3 5H16zM18 56h12v4H18zM26 52h2.500v4H26z" fill="#15103a"/>' + range(4, i => `<rect x="${19.3 + i * 2.7}" y="57.300" width="1.500" height="1.500" fill="#ffc978"/>`),
  windows: fade('a', [0, '#12566b'], [1, '#0a1c36']) + sheet('url(#a)') + '<path d="M18 14h64v86H18z" fill="#0b1630"/>' +
    range(30, i => `<rect x="${24 + i % 5 * 11}" y="${21 + Math.floor(i / 5) * 12.5}" width="7.500" height="8.500" rx=".6" fill="${[1, 5, 8, 12, 14, 18, 21, 25, 28].includes(i) ? ['#ffc663', '#ff9f5a', '#ffe0a0'][i % 3] : '#1b3050'}"/>`),
  contour: sheet('#2c1f5a') + range(9, n => { const r = 6 + n * 6.4; return '<path fill="none" stroke="#c9a7ff" stroke-width="1.100" opacity="' + (1 - n * .08) + '" d="M' + Array.from({ length: 73 }, (_, i) => { const a = i * Math.PI / 36, k = r * (1 + .17 * Math.sin(3 * a + 1 + n * .1) + .08 * Math.sin(5 * a)); return (46 + k * Math.cos(a)).toFixed(2) + ' ' + (54 + k * Math.sin(a)).toFixed(2); }).join('L') + 'z"/>'; }) + '<circle cx="46" cy="54" r="2.600" fill="#ff9fb8"/>',
  steam: fade('a', [0, '#0f5a55'], [1, '#08202c']) + sheet('url(#a)') + range(11, i => `<path fill="none" stroke="#a9f2d8" stroke-width="1.700" stroke-linecap="round" opacity="${.35 + .6 * Math.sin((i + .5) / 11 * Math.PI)}" transform="translate(${15 + i * 7} 0)" d="M${range(31, k => (k ? 'L' : '') + (3.2 * Math.sin(k * .42 + i * .5)).toFixed(2) + ' ' + (20 + k * 2))}"/>`),
  drum: sheet('#f2b8a6') + fade('a', [0, '#1d1a46'], [1, '#3a3580']) + '<circle cx="50" cy="50" r="36" fill="#fbe5d8"/><circle cx="50" cy="50" r="29" fill="url(#a)"/><path d="M21.500 55q7-6 14.250 0t14.250 0 14.250 0 14.250 0A29 29 0 0 1 21.500 55z" fill="#7fa4ff"/><path d="M56 28a13 13 0 1 0 9 20 11 11 0 0 1-9-20z" fill="#ffe9c9"/>',
  mast: fade('a', [0, '#dbe8ff'], [1, '#7c93e2']) + sheet('url(#a)') + '<path d="M50 34 36 100M50 34l14 66M45.500 56h9M42.300 71h15.400M39 86h22M45.500 56l12.200 15L39 86M54.500 56 42.300 71 61 86" fill="none" stroke="#1b2053" stroke-width="2"/><circle cx="50" cy="32" r="3.400" fill="#ff7f8f"/>' +
    range(3, i => `<path fill="none" stroke="#fff" stroke-width="2.200" stroke-linecap="round" d="M${40 - i * 8} ${22 - i * 7}a${14 + i * 11} ${14 + i * 11} 0 0 0 0 ${20 + i * 14}M${60 + i * 8} ${22 - i * 7}a${14 + i * 11} ${14 + i * 11} 0 0 1 0 ${20 + i * 14}"/>`),
  phases: sheet('#0d0e22') + range(9, i => { const x = 22 + i % 3 * 28, y = 22 + Math.floor(i / 3) * 28, k = (i - 4) / 4, r = 9.5; return `<circle cx="${x}" cy="${y}" r="${r}" fill="#23264a"/><path fill="#f3e7cf" d="M${x} ${y - r}A${r} ${r} 0 0 ${k < 0 ? 1 : 0} ${x} ${y + r}A${(r * Math.abs(1 - 2 * Math.abs(k))).toFixed(2)} ${r} 0 0 ${(k < 0) === (Math.abs(k) > .5) ? 0 : 1} ${x} ${y - r}z"/>`; }),
  paper: fade('a', [0, '#ffb39a'], [.7, '#e77ba6']) + sheet('url(#a)') + '<circle cx="70" cy="27" r="11" fill="#fff0dc"/>' + ['#c566a8', '#9450a8', '#663fa0', '#402f86', '#241f5c'].map((c, i) => `<path fill="${c}" d="${wave(42 + i * 12, 4.5, 11 + i * 1.5, i * 1.9)}V100H0z"/>`).join(''),
  ring: fade('a', [0, '#4a1238'], [1, '#10071a']) + sheet('url(#a)') + '<radialGradient id="b"><stop offset=".66" stop-color="#ffb36b"/><stop offset=".76" stop-color="#ff6d5a" stop-opacity=".5"/><stop offset="1" stop-color="#ff5a6d" stop-opacity="0"/></radialGradient><circle cx="50" cy="50" r="40" fill="url(#b)"/><circle cx="50" cy="50" r="26.500" fill="#0c0613"/><circle cx="68.500" cy="31.500" r="2.600" fill="#fff4dd"/>',
  wires: fade('a', [0, '#1b2a63'], [.6, '#7a4f97'], [1, '#f08f86']) + sheet('url(#a)') + ['M0 12 100 46', 'M0 24 100 50', 'M0 38 100 54', 'M100 20 0 62', 'M100 32 0 70'].map(d => `<path d="${d}" stroke="#0d1233" stroke-width="1.300"/>`).join('') + '<path d="M0 88h100v13H0zM72 40h3v50h-3z" fill="#0d1233"/><circle cx="73.500" cy="41" r="4" fill="#ffd99a"/>',
  pines: fade('a', [0, '#0b1a3c'], [1, '#1d6a6a']) + sheet('url(#a)') + `<path d="${wave(30, 7, 15, 0)}V44Q50 30 0 50z" fill="#8dffc8" opacity=".55"/>` +
    [['#14505a', 62, 15, 0], ['#0d3544', 74, 20, 7], ['#071c2b', 88, 25, 0]].map(([c, y, w, s]) => `<path fill="${c}" d="M0 100${range(9, i => `L${i * w - s} ${y + 8}L${i * w - s + w / 2} ${y - 22}`)}V100z"/>`).join(''),
  orbit: sheet('#16143f') + [[44, 15, '#8d86e8'], [34, 10.5, '#a79cf5'], [23, 6.5, '#c9bcff']].map(([a, b, c]) => `<ellipse cx="50" cy="50" rx="${a}" ry="${b}" transform="rotate(-28 50 50)" fill="none" stroke="${c}" stroke-width="1"/>`).join('') + '<circle cx="50" cy="50" r="9" fill="#ffb18f"/><circle cx="84" cy="25" r="4.200" fill="#8ff0d6"/><circle cx="25" cy="69" r="3" fill="#f7c6ff"/><circle cx="33" cy="52" r="1.800" fill="#fff"/>',
  umbrellas: sheet('#f6e6d4') + range(16, i => { const x = i % 4 * 25, y = Math.floor(i / 4) * 25; return `<path fill="${['#ef7f74', '#2b2c68', '#8fa0f0', '#f2b65f'][(i + Math.floor(i / 4)) % 4]}" d="M${x} ${y + 12.5}a12.500 12.500 0 0 1 25 0z"/><path d="M${x + 12.5} ${y + 12}v9" stroke="#2b2c68" stroke-width="1"/>`; }),
  errand: fade('a', [0, '#04263a'], [1, '#0f7a7c']) + sheet('url(#a)') + '<linearGradient id="b" x1="1" x2="0" y1="0" y2="1"><stop offset=".1" stop-color="#eafff0" stop-opacity="0"/><stop offset="1" stop-color="#f4ffd9"/></linearGradient><path d="M92 8 34 72a5.600 5.600 0 0 1-8-8z" fill="url(#b)"/><circle cx="29.500" cy="68.500" r="6" fill="#fbffe6"/>' + [[18, 22], [40, 14], [72, 62], [85, 48], [60, 84], [14, 88]].map(([x, y]) => `<circle cx="${x}" cy="${y}" r=".9" fill="#d8fff2"/>`).join(''),
  doors: sheet('#1c1038') + ['#3a1f63', '#6a3590', '#a456b4', '#e487c0', '#ffd0cf'].map((c, i) => `<path fill="${c}" d="M${14 + i * 7} 100V${44 + i * 5}a${36 - i * 7} ${36 - i * 7} 0 0 1 ${72 - i * 14} 0V100z"/>`).join(''),
  beam: sheet('#101a44') + '<path d="M40 38 100 8v42z" fill="#ffe9b0" opacity=".9"/><path d="M40 38 0 30v18z" fill="#ffe9b0" opacity=".35"/><path d="M34 46h12l4 54H30z" fill="#f4f0ff"/><path d="M33 62h14.200l.9 11H32z" fill="#e5636f"/><path d="M34 32h12v14H34zM32 32l8-7 8 7z" fill="#e5636f"/><circle cx="40" cy="39" r="3.400" fill="#fffbe6"/>',
  tram: fade('a', [0, '#272063'], [1, '#7d4d9f']) + sheet('url(#a)') + '<path d="M0 84h100v17H0z" fill="#130f33"/><path d="M40 12h20M50 12v10" stroke="#130f33" stroke-width="2"/><rect x="26" y="20" width="48" height="66" rx="9" fill="#f0a3c4"/><rect x="31" y="32" width="38" height="25" rx="4" fill="#ffe2a8"/><path d="M50 32v25" stroke="#f0a3c4" stroke-width="2"/><rect x="38" y="24.500" width="24" height="4" rx="1.500" fill="#2b2160"/><circle cx="36" cy="70" r="4" fill="#fffbe6"/><circle cx="64" cy="70" r="4" fill="#fffbe6"/><path d="M30 86h8v4h-8zM62 86h8v4h-8z" fill="#130f33"/>',
  rain: fade('a', [0, '#31508f'], [1, '#101a3d']) + sheet('url(#a)') + range(26, i => { const x = (i * 37) % 108, y = (i * 53) % 96; return `<path d="M${x} ${y}l-4 11" stroke="#b9d4ff" stroke-width="1.500" stroke-linecap="round" opacity="${.35 + i % 4 * .2}"/>`; }),
  face: fade('a', [0, '#b7a2ff'], [1, '#f2a5c4']) + sheet('url(#a)') + '<path d="M58 20a32 32 0 1 0 22 48 26 26 0 0 1-22-48z" fill="#fff8ec"/>',
};
// Two drawings in one file must not share a gradient, so each gets its own names.
const inner = name => drawings[name].replace(/(id="|url\(#)([abc])\b/g, `$1${name}-$2`);
const picture = body => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="640" height="640" viewBox="0 0 100 100">${body}</svg>`);
export const covers = Object.fromEntries(Object.keys(drawings).map(name => [name, picture(inner(name))]));
// A playlist without a cover of its own shows four of its songs.
const four = names => picture(names.map((n, i) => `<svg x="${i % 2 * 50}" y="${i > 1 ? 50 : 0}" width="50" height="50" viewBox="0 0 100 100">${inner(n)}</svg>`).join(''));

const album = {
  ferry: ['Moth Ferry', 'Harbor With No Boats'], beam: ['Moth Ferry', 'Signals for Nobody'], windows: ['Cinder Almanac', 'Ninety Nights'], ring: ['Cinder Almanac', 'The Sun Is Out of Office'],
  contour: ['Slow Cartographer', 'Maps of Sleeping Towns'], pines: ['Slow Cartographer', 'North of the North Line'], steam: ['Oolong Static', 'Steam and Signal'], orbit: ['Oolong Static', 'Low Orbit Tea'],
  drum: ['Halfmoon Laundry', 'Warm Cycle'], doors: ['Halfmoon Laundry', 'Basement Light'], mast: ['Tin Orchard Radio', 'Frost Band'], wires: ['Tin Orchard Radio', 'Line 4 After Dark'],
  phases: ['Lantern Dialect', 'Small Hours Grammar'], errand: ['Lantern Dialect', 'Bright Errand'], paper: ['Paper Tidewater', 'Folded Sea'], umbrellas: ['Paper Tidewater', 'Umbrella Season'],
};
export const songs = `ferry Moon on the Slipway 4:12|mast Snow on Tram Wires 3:36|windows Nine Lit Windows 3:48|contour A Map of Your Street 5:03|steam Kettle at Three 2:57|paper Folded Twice, Then Sea 4:20|phases Lamplight Arithmetic 3:31|errand Errand for a Comet 3:09
orbit Saucer Orbit 4:44|doors Stairwell Choir 3:22|pines Last Stop Is Forest 6:01|umbrellas Umbrellas, Unclaimed 3:15|wires Line 4 Sings 2:49|beam Nobody on the Radio 4:05|drum Pockets Full of Receipts 3:27|ring Gone for Lunch, the Sun 3:58
drum Socks of the Moon 3:02|phases Moon, Comma, Moon 2:38|contour Moon Above the Ring Road 4:31|doors Dryer Number Six 3:40|orbit Tea With the Moon Off 3:53|drum Lint and Starlight 4:16`
  .split(/[|\n]/).map((line, i) => {
    const [, cover, name, min, sec] = line.match(/^(\w+) (.+) (\d+):(\d+)$/), [artists, title] = album[cover];
    return { uri: 'song:' + i, name, artists, album: title, album_uri: 'album:' + cover, cover: covers[cover], art: covers[cover], duration_ms: (min * 60 + +sec) * 1000 };
  });
export const me = { id: 'moss', name: 'moss', image: covers.face };

const group = (kind, key, name, sub, by, cover, list) => ({ key, uri: key, kind, name, sub, by, cover, art: cover, count: list.length, list });
const playlist = (name, cover, list) => group('Playlist', 'playlist:' + name, name, `${list.length} songs`, me.name, cover, list);
const pick = (...n) => n.map(i => songs[i]);
const albums = Object.entries(album).map(([cover, [by, name]]) => group('Album', 'album:' + cover, name, by, by, covers[cover], songs.filter(s => s.album === name)));
export const library = {
  playlists: [
    playlist('last tram home', covers.tram, songs.slice(0, 16)),
    playlist('kitchen after two', four(['steam', 'drum', 'orbit', 'umbrellas']), pick(4, 8, 14, 11, 16, 20, 21)),
    playlist('rain on the skylight', covers.rain, pick(11, 5, 9, 2, 6, 12, 13, 19, 3)),
    playlist('maps for sleeping', four(['contour', 'pines', 'phases', 'beam']), pick(3, 10, 18, 6, 17, 13)),
    playlist('november, indoors', covers.doors, pick(9, 19, 1, 4, 15, 7, 2, 0)),
    playlist('soft machines', four(['mast', 'wires', 'windows', 'ring']), pick(1, 12, 2, 15, 8)),
    playlist('one more stop', covers.errand, pick(7, 10, 0, 12, 5, 14)),
    playlist('do not skip', four(['paper', 'ferry', 'errand', 'doors']), pick(5, 0, 7, 9, 17, 20)),
  ],
  albums,
  artists: [...new Set(albums.map(a => a.by))].map(name => group('Artist', 'artist:' + name, name, 'Artist', '', albums.find(a => a.by === name).cover, songs.filter(s => s.artists === name))),
};
