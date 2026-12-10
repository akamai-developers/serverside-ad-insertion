# ssai

The ad service of the SSAI demo. It has two routes:

| Route | Component | What it does |
|---|---|---|
| `POST /` | `ssai` (Rust) | Takes an HLS media playlist as the body and returns it with ad segments inserted after a video segment (the first by default, see `X-POS`). Ad segment URIs are rewritten to `/ad/<file>.ts`, and both ad boundaries get `#EXT-X-DISCONTINUITY` so players reset their decoder for the separately encoded ad. |
| `GET /ad/...` | `ad-vids` (static file server) | Serves the ad segments from `ad-videos/`. |

The `X-PET` request header chooses the ad category: `cat` or `dog`. A missing or
unknown value picks one at random. That only happens when you call it directly:
the gateway always sends `cat` or `dog`. Within the category, one of two ads is picked at
random. If the posted body isn't a valid media playlist, it's returned unchanged.

The `X-POS` request header sets after which video segment the ad is inserted
(default `1`). The gateway sends its `insert_ad_position` setting here.

You normally don't call this service directly. `ssai-gateway` calls it.

## Run locally

```bash
spin build
spin up --listen 127.0.0.1:3002
```

Try it:

```bash
curl -s -X POST -H 'X-PET: cat' -H 'X-POS: 1' \
  --data-binary @../ssai-akaverse/assets/videos/video-one.m3u8 \
  http://127.0.0.1:3002/
```

## Test

```bash
cargo test
```

## Adding ads

Chunk the ad video with `ffmpeg` (see the main `ssai.md`) and put the `.m3u8` and
`.ts` files in `ad-videos/`. Files must be named `<category>-<one|two>.m3u8`. To add
categories or files, update `AD_CATEGORIES` / `AD_FILE_NAMES` in `src/insert.rs`.
