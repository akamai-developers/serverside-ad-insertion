# ssai-gateway

The front door of the SSAI demo. The browser talks only to this Spin app. It
inserts ads into HLS manifests, resizes thumbnails, and proxies everything else to
the origin. It replaces the Akamai EdgeWorker used by earlier versions of the demo.

## Routes

| Request | What happens |
|---|---|
| `GET /videos/*.m3u8` | Fetch the manifest from origin and POST it to the ad service, which inserts ads. If the ad service fails, the original manifest is served, so the video plays without ads. |
| `GET /thumbnails/*` | Stream the image from origin straight into a POST to the resizer with the configured dimensions. The gateway never holds the whole image in memory. Sources over 10 MB are rejected with `502`. |
| `GET`/`HEAD /ad/*` | Proxy to the ad service (ad segments). |
| `GET /videos/*` (segments) and any other `GET`/`HEAD` | Proxy to origin. This includes `HEAD` on manifests and thumbnails, which skips ad insertion and resizing. |
| other methods | `405 Method Not Allowed` |

Upstream errors (origin 404 and so on) are passed through. If an upstream can't
be reached, the gateway returns `502`.

When proxying, the gateway forwards `Range`, `If-None-Match` and
`If-Modified-Since` upstream. It passes back `Content-Type`, `Content-Length`,
`Cache-Control`, `ETag`, `Last-Modified`, `Accept-Ranges` and `Content-Range`,
so browsers can revalidate cached segments (`304`). Paths ending in `/` get
`text/html` if the origin sends no content-type.

### Choosing the ad category

The ad service has `cat` and `dog` ads. In the gateway this is the `Pet` enum
(`src/rules.rs`), with `Pet::Cat` as the default. The gateway always tells the ad
service which pet to use: the value of the request's `X-Pet` header
(case-insensitive), or the `default_pet` variable if the header is missing or
unknown (say `X-Pet: hamster`). If `default_pet` isn't valid either, it's `cat`.

Manifest responses carry `Vary: X-Pet`, so caches keep the cat and dog versions
apart.

## Code layout

The gateway uses [axum](https://docs.rs/axum) for routing, so the whole request
map is one readable block in `src/lib.rs`:

```rust
Router::new()
    .route("/videos/{file}",      get(video).head(video_head))
    .route("/thumbnails/{*path}", get(thumbnail).head(origin))
    .route("/ad/{*path}",         get(ad_segment).head(ad_segment))
    .route("/",                   get(origin).head(origin))
    .route("/{*path}",            get(origin).head(origin))
```

| File | What's in it |
|---|---|
| `src/lib.rs` | Spin entry point, the router, request logging |
| `src/handlers.rs` | One handler per job: `video` (manifest with ads, or a segment), `thumbnail`, `ad_segment`, `origin` |
| `src/upstream.rs` | Outgoing requests: streaming proxy, header forwarding, buffered fetch |
| `src/error.rs` | `GatewayError`, mapping each failure to its status and message |
| `src/config.rs` | Spin variables: URLs, default pet, thumbnail size |
| `src/rules.rs` | Pure rules with unit tests: pet selection, URL joining, limits, header lists |

Notes:

- axum's router can't match on a file extension (`/videos/{name}.m3u8` is
  rejected), so `video` checks for `.m3u8` itself.
- HEAD has its own handlers. Otherwise axum would answer HEAD by running the GET
  handler, which would insert ads or resize images just to throw the body away.
- Methods other than GET and HEAD get `405` from the router.

## Variables

| Variable | Default | Description |
|---|---|---|
| `origin_url` | `http://127.0.0.1:3001` | Base URL of `ssai-akaverse` |
| `ad_service_url` | `http://127.0.0.1:3002` | Base URL of `ssai` |
| `resizer_url` | `http://127.0.0.1:3003` | Base URL of `ssai-image-resizer` |
| `thumbnail_width` | `480` | Thumbnail width in px, 1–4000 |
| `thumbnail_height` | `380` | Thumbnail height in px, 1–4000 |
| `default_pet` | `cat` | `cat` or `dog`. Anything else falls back to `cat` |

The URL variables must be absolute `http(s)` URLs. If one is invalid, every
request gets a `500` naming the variable. An invalid thumbnail size only breaks
`/thumbnails/*`.

`allowed_outbound_hosts` is built from the three URL variables, so you never need to
edit `spin.toml` to point at different hosts.

Override variables locally with environment variables, for example
`SPIN_VARIABLE_DEFAULT_PET=dog spin up`, or at deploy time with `--variable`.

## Run locally

```bash
spin build
spin up --listen 127.0.0.1:3000
```

To run the whole demo at once, use `../run-local.sh`.

## Test

```bash
cargo test
```

## Deploy to Akamai Functions

Deploy the three backends first, then point the gateway at them:

```bash
spin build
spin aka deploy \
  --variable origin_url=https://<akaverse-app-url> \
  --variable ad_service_url=https://<ssai-app-url> \
  --variable resizer_url=https://<image-resizer-app-url>
```
