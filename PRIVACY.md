# what lucid keeps, and the terms

there is no lucid server. lucid talks to spotify and to nobody else.

## what it keeps on your pc

| what | where |
|---|---|
| your client ID | `%APPDATA%\lucid\client.txt` |
| your spotify sign-in, encrypted by windows for your user | `%APPDATA%\lucid\login.bin` |
| your spotify name, the address of your picture, the names of your playlists, albums and artists | `%LOCALAPPDATA%\lucid\library.json` |
| your liked songs | `%LOCALAPPDATA%\lucid\liked.json` |
| the window's place, the volume, the two switches in the settings | the same two folders |
| covers the window has shown, so they needn't load again | `%LOCALAPPDATA%\lucid\webview` |
| logs of the engine and its updates | `%LOCALAPPDATA%\lucid` |
| your soloist api key and the engine's own sign-in, written by spotify's engine | `%LOCALAPPDATA%\soloist\data` |

the copies of your library are there so the window isn't empty while it asks spotify for the current one. the api key goes from the window straight to the engine. lucid keeps no copy and writes it into no log.

## who it talks to

- `accounts.spotify.com` and `api.spotify.com`: signing in, your library, search, playing
- spotify's picture servers: covers
- `soloist-builds.spotifycdn.com`: the engine, and its next version when the old one expires
- the engine itself talks to spotify, lucid talks to the engine without leaving your pc

nobody else. no ads, no counting, no crash reports.

the window is drawn by webview2, a part of windows. like the rest of windows it can send diagnostic data to microsoft. [your windows settings](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy) decide how much, and lucid switches its crash reports off.

## getting rid of it

settings, **disconnect** deletes the sign-in and the copies of your library. [spotify's list of connected apps](https://www.spotify.com/account/apps/) takes the permission back on their side too.

to remove everything, close lucid and delete the folders above and `%LOCALAPPDATA%\Programs\Soloist`.

## the terms

if you connect your spotify account to lucid, you agree to this:

- lucid's author answers for lucid. spotify doesn't, and isn't liable for it.
- lucid comes as it is, under the [MIT licence](LICENSE). no promises are made on spotify's behalf, and all implied warranties for the spotify platform, the spotify service and spotify content are excluded, among them merchantability, fitness for a particular purpose and non-infringement.
- you don't change the spotify platform, service or content, build derivative works from them, decompile them, reverse-engineer them or take them apart, as far as the law allows this rule.
- spotify is a third-party beneficiary of these terms and may enforce them directly.
- your contract with spotify stays as it is. lucid is for your own, private listening.

questions: [open an issue](https://github.com/fvtr/lucid/issues). leave your codes and logs out of it.
