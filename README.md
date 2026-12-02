# Server-Side Ad Insertion and Image Resizing

This demo shows how Spin apps can do Server-Side Ad Insertion (SSAI) in HLS video
streams and resize images into thumbnails. Everything runs as Spin apps, either
locally or on Akamai Functions.

## Architecture

The demo has four Spin apps:

| App | Folder | Role |
|---|---|---|
| Gateway | [`ssai-gateway`](./ssai-gateway/) | The single front door. Routes requests and calls the other apps. Rust. |
| Origin | [`ssai-akaverse`](./ssai-akaverse/) | Static file server for the **AkaPaws** web frontend, video manifests, segments and thumbnails. |
| Ad service | [`ssai`](./ssai/) | Inserts ad segments into manifests and serves the ad segments. Rust plus a static file server. |
| Image resizer | [`ssai-image-resizer`](./ssai-image-resizer/) | Resizes images to the requested dimensions. Rust. |

The browser only talks to the gateway. Earlier versions of this demo used an Akamai
EdgeWorker for the gateway's job. The Spin gateway replaces it, so no Property
Manager or EdgeWorker setup is needed.

## How it works

### Server-Side Ad Insertion (SSAI)

The video is streamed with HLS. The player first requests a manifest (`.m3u8`) listing
the video segments it needs. The gateway fetches that manifest from the origin and asks
the ad service to insert ad segments, which go after the first video segment. Then
it returns the rewritten manifest, with both ad boundaries marked by `#EXT-X-DISCONTINUITY` because the ad is a separate encode. The player fetches the regular segments and the ad
segments (`/ad/*`) through the gateway.

If the ad service is unavailable, the gateway serves the original manifest, so the
video still plays, just without ads.

![Sequence diagram: the browser requests a manifest from the gateway, the gateway fetches it from the origin and has the ad service insert ads, then segments are proxied from the origin and ad segments from the ad service](docs/images/ssai-flow.svg)

### Choosing the ad

The ad service has `cat` and `dog` ads. In the AkaPaws frontend, use the
**Cats / Dogs** switch in the top-right corner. It sends an `X-Pet: cat` /
`X-Pet: dog` header with the manifest request. An orange badge shows over the
player while the ad plays.

Outside the browser, send the `X-Pet` header yourself or set the gateway's
`default_pet` variable. Without either, or with an unknown value, it's cat.

### Image resizing

When the browser requests `/thumbnails/*`, the gateway fetches the image from the
origin and posts it to the image resizer. The resizer resizes it to
`thumbnail_width` × `thumbnail_height` (480×380 by default) and returns it
as a JPEG. The resizer accepts sizes up to 4000px on a side, for both the
requested size and the uploaded image.

![Sequence diagram: the browser requests a thumbnail, the gateway streams the origin image into the image resizer and returns the 480×380 JPEG](docs/images/thumbnail-flow.svg)

## Gateway configuration

The gateway is configured with Spin variables:

| Variable | Default | Description |
|---|---|---|
| `origin_url` | `http://127.0.0.1:3001` | Base URL of `ssai-akaverse` |
| `ad_service_url` | `http://127.0.0.1:3002` | Base URL of `ssai` |
| `resizer_url` | `http://127.0.0.1:3003` | Base URL of `ssai-image-resizer` |
| `thumbnail_width` | `480` | Thumbnail width in px, 1–4000 |
| `thumbnail_height` | `380` | Thumbnail height in px, 1–4000 |
| `default_pet` | `cat` | `cat` or `dog`. Anything else falls back to `cat` |

See [`ssai-gateway/README.md`](./ssai-gateway/README.md) for details.

## Prerequisites

- [Spin](https://spinframework.dev/install) 4.x
- Rust with the `wasm32-wasip2` target: `rustup target add wasm32-wasip2`
- For deploying: the `aka` plugin (`spin plugins install aka`) and `spin aka login`

## Run locally

```bash
./run-local.sh
```

This builds and starts all four apps. If one of them fails to start, the script
stops the others and exits with an error.

| App | URL |
|---|---|
| Gateway (open this) | http://127.0.0.1:3000 |
| Origin | http://127.0.0.1:3001 |
| Ad service | http://127.0.0.1:3002 |
| Image resizer | http://127.0.0.1:3003 |

Quick checks:

```bash
curl -s -H 'X-Pet: cat' http://127.0.0.1:3000/videos/video-one.m3u8   # contains /ad/cat-... segments
curl -s http://127.0.0.1:3000/thumbnails/thumbnail-one.jpg -o t.jpg  # 480x380 JPEG
```

Press `Ctrl+C` to stop everything.

## Deploy to Akamai Functions

Deploy the three backends first and note their URLs:

```bash
(cd ssai-akaverse && spin aka deploy)
(cd ssai && spin build && spin aka deploy)
(cd ssai-image-resizer && spin build && spin aka deploy)
```

Then deploy the gateway, pointing it at them:

```bash
cd ssai-gateway
spin build
spin aka deploy \
  --variable origin_url=https://<akaverse-app-url> \
  --variable ad_service_url=https://<ssai-app-url> \
  --variable resizer_url=https://<image-resizer-app-url>
```

Open the gateway's URL, pick cats or dogs, and play a video.

## Chunking the videos

Videos have to be split into HLS segments with `ffmpeg`:

```bash
ffmpeg -i <input> -vf "scale=1280:720" -c:v libx264 -preset fast -crf 23 -start_number 0 -hls_time 5 -hls_list_size 0 -hls_flags independent_segments -an -f hls <output_name>.m3u8
```

Both the origin videos and the ad videos have to be chunked this way. Put the
origin's manifests and `.ts` files in `ssai-akaverse/assets/videos`, and the ad
service's in `ssai/ad-videos`.
