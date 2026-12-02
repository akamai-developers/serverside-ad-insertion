# ssai-akaverse (AkaPaws origin)

The origin of the SSAI demo. It's a static file server (`spin-fileserver`) that
serves the **AkaPaws** web frontend, the HLS video manifests and segments, and
the full-size thumbnails. In the demo, everything is served through
`ssai-gateway`, which inserts ads into the manifests and resizes the thumbnails.

## Contents of `assets/`

| Path | What it is |
|---|---|
| `index.html`, `styles.css`, `app.js` | The AkaPaws frontend: plain HTML, CSS and an ES module, with no framework and no build step |
| `hls.min.js` | [hls.js](https://github.com/video-dev/hls.js) 1.7.4, vendored |
| `fonts/` | Bricolage Grotesque (variable), self-hosted, SIL Open Font License (`OFL.txt`) |
| `favicon.svg` | Paw icon |
| `videos/` | HLS manifests (`.m3u8`) and segments (`.ts`) |
| `thumbnails/` | Full-size thumbnails, resized on the fly by the gateway |

## How the frontend works

- Clicking a card opens the video in a player overlay.
- The **Cats / Dogs** switch in the top-right sets which ad gets stitched in. It
  sends an `X-Pet: cat|dog` header with the HLS requests (hls.js `xhrSetup`), the
  gateway passes that on to the ad service, and the choice is remembered in
  `localStorage`. Flipping it while a video is open reloads the video with the
  other ad. Older iOS Safari, which plays HLS natively, can't send the header and
  gets the gateway's `default_pet`.
- While an ad segment plays (any segment under `/ad/`), an orange badge shows over
  the player. Safari's native HLS player has no segment events, so the badge is
  only shown when hls.js is used.

To add a video, chunk it (see `../ssai.md`), drop the files in `assets/videos/`
and a thumbnail in `assets/thumbnails/`, and add an entry to `VIDEOS` in `app.js`.

## Run locally

```bash
spin up --listen 127.0.0.1:3001
```

Run it through the gateway to see the ads and resized thumbnails (`../run-local.sh`).
