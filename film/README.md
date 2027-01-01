`loop.mjs` films the real interface in `ui/` with made-up songs and hand-drawn covers, and writes `assets/loop.webp` and `assets/still.webp`.
Once: `npm i --no-save playwright-core sharp` and `npx playwright-core install chromium-headless-shell` in this folder.
Then `node loop.mjs`, or `node loop.mjs path/to/ui path/to/output`. It takes two to four minutes. The film plays out the same every time, only faint stars may differ by a shade.
