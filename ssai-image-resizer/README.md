# ssai-image-resizer

The image resizer of the SSAI demo. POST an image and get a JPEG back. The
gateway uses it to turn full-size thumbnails into 480×380 cards.

Built with the Spin Rust SDK and the [`image`](https://crates.io/crates/image) crate.

## API

`POST /?width=W&height=H` with the image as the request body.

| Input | Result |
|---|---|
| JPEG, PNG, WebP or GIF, with `width` and `height` | `200`, `image/jpeg`, resized to exactly W×H |
| No `width`/`height` | `200`, `image/jpeg`, same size, re-encoded |
| `width`/`height` not a whole number from 1 to 4000, or only one of them given | `400` |
| Input image wider or taller than 4000px | `413` |
| Body isn't a supported image | `415` |
| Any method other than POST | `405` |

Output is JPEG at quality 75, resized with a Lanczos3 filter.

## Run locally

```bash
spin build
spin up --listen 127.0.0.1:3003
```

Try it:

```bash
curl -s -X POST --data-binary @../ssai-akaverse/assets/thumbnails/thumbnail-one.jpg \
  'http://127.0.0.1:3003/?width=480&height=380' -o thumb.jpg
```

## Test

```bash
cargo test
```
