# probatio-xvm demo (recorded walkthrough)

A ~42s 1080p MP4 that walks the cross-VM cheat table using **real signed receipts** from the
pipeline (revm EVM leg + LiteSVM SVM leg), then shows a tampered receipt being rejected by
`verify_as(pinned attestor)`.

## Regenerate

```sh
# 1. real receipts from the actual pipeline (offline, no RPC)
cargo run --manifest-path ../Cargo.toml --example demo_receipts > receipts.json

# 2. reuse an existing puppeteer install (no network needed); adjust path if dyd moves
ln -sfn ../../../dyd/node_modules node_modules

# 3. record → out/probatio-xvm-demo.mp4  (headless Chromium + puppeteer-screen-recorder)
node record.mjs
```

`index.html` is self-contained (inline CSS/JS); it fetches `receipts.json` and auto-plays.
`record.mjs` serves the folder over loopback http, drives the page to `window.__demoDone`, and
encodes libx264/yuv420p 1080p30. The MP4 and `node_modules` are git-ignored (kept out of history).
