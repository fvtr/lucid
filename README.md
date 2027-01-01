# lucid

a light spotify player for windows. your library, search and the queue, under a slow night sky.

![a playlist, a click on a song, a heart, a search for "moon", then only the cover](assets/loop.webp)

*the real window, with made-up songs. [a still](assets/still.webp)*

the sound comes from spotify's own engine for small devices, [soloist](https://developer.spotify.com/documentation/soloist). lucid is the window around it: one exe of about 2.3 MB, no electron, no installer. you need windows 10 or 11, spotify premium, and two codes that only spotify can give you. lucid asks for them when it starts.

## build it

on windows, with [rust](https://rustup.rs):

```
git clone https://github.com/fvtr/lucid
cd lucid
cargo run --release
```

on a mac or linux, with [cargo-xwin](https://github.com/rust-cross/cargo-xwin): `./release.sh`.

there is no exe to download. everybody needs their own codes anyway, and this way you know what you run.

## the two codes

the first start opens this, and it waits until you're done:

![the setup: one field for the client ID, one for the api key, and the redirect address to copy](assets/setup.webp)

1. **a client ID**, for your library, search and likes. make an app on [spotify's dashboard](https://developer.spotify.com/dashboard). any name will do. tick web api and give it the redirect address `http://127.0.0.1:8898/login`. paste the client ID and sign in. there is no secret to paste, lucid doesn't need it.
2. **a soloist api key**, for the sound. [make one here](https://developer.spotify.com/dashboard/soloist) and paste it. lucid downloads the engine from spotify, checks that spotify signed it, and hands it the key.
3. in spotify on your phone or this pc, open devices and pick **lucid**. once. if it isn't there: both have to be on the same network, and the firewall has to let soloist through.

both codes are yours alone, spotify doesn't want them passed around. `LUCID_CLIENT_ID` puts a client ID into your own build, then step 1 is only signing in:

```
$env:LUCID_CLIENT_ID = "your client id"
cargo build --release
```

## keys

| | |
|---|---|
| ctrl+k | search |
| space | play or pause |
| arrows | back or forward in the song |
| shift+arrows | another song |
| media keys | work too. next wants a double press, so a stray finger doesn't cost you the song |

## what it can't do

- **nothing works without premium.** that's spotify's rule, not mine.
- **playlists that spotify makes itself** (discover weekly and the like) and some you only follow show no songs, because spotify doesn't hand out the list. they play.
- no offline music, no lyrics.
- the engine expires 90 days after spotify built it. lucid notices and gets the next one, which takes a minute.
- it's made for one person and one pc. two copies on two pcs are two devices in spotify.

## how it works

- the window is windows' own webview with a page in it (`ui/`, no framework). around it sits rust.
- lucid starts soloist without a window and talks to it over a socket that only this pc can reach. if the engine dies, it starts a new one. if lucid dies, windows ends the engine with it.
- library and search go through spotify's web api, with the sign-in that needs no secret (pkce).
- while the window is in the background, the sky stands still and costs nothing.

[what lucid keeps on your pc, and the terms](PRIVACY.md).

`cargo test` checks everything that doesn't need windows, also on a mac. `node tests/page.mjs` walks through the setup in a browser. `lucid.exe --shot picture.png` draws the window with made-up songs. how the film is made: [film](film/README.md).

## others

- [spotify-player](https://github.com/aome510/spotify-player) is a full player in the terminal.
- [psst](https://github.com/jpochyla/psst) is a fast native one for windows, mac and linux.
- [spicetify](https://github.com/spicetify/cli) changes the look of spotify's own app.

## licence

MIT. the fonts are inter and poppins ([OFL](ui/fonts-OFL.txt)). soloist isn't in here and isn't mine, spotify's terms apply to it.

lucid isn't made, checked or supported by spotify. songs, covers and sound come from spotify. written with claude, which is named in every commit.
