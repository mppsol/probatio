// Records the probatio-xvm demo page to MP4 via headless Chromium + puppeteer-screen-recorder.
// Serves ./ over http (so fetch('./receipts.json') works), drives the auto-playing page until
// window.__demoDone, then stops. Output: ./out/probatio-xvm-demo.mp4
//
// Reuses an existing puppeteer install (no network): symlink node_modules first, e.g.
//   ln -s ../../../dyd/node_modules probatio-xvm/demo/node_modules   (done by run.sh)

import http from "node:http";
import { readFile } from "node:fs/promises";
import { createReadStream } from "node:fs";
import { mkdir } from "node:fs/promises";
import { dirname, join, extname } from "node:path";
import { fileURLToPath } from "node:url";

import puppeteer from "puppeteer";
import { PuppeteerScreenRecorder } from "puppeteer-screen-recorder";

const HERE = dirname(fileURLToPath(import.meta.url));
const OUT = join(HERE, "out", "probatio-xvm-demo.mp4");
const W = 1920, H = 1080;

const TYPES = { ".html":"text/html", ".json":"application/json", ".js":"text/javascript", ".css":"text/css" };

function serve(root) {
  return new Promise((resolve) => {
    const srv = http.createServer(async (req, res) => {
      let p = decodeURIComponent(req.url.split("?")[0]);
      if (p === "/" ) p = "/index.html";
      const file = join(root, p);
      try {
        const data = await readFile(file);
        res.writeHead(200, { "Content-Type": TYPES[extname(file)] || "application/octet-stream" });
        res.end(data);
      } catch {
        res.writeHead(404); res.end("not found");
      }
    });
    srv.listen(0, "127.0.0.1", () => resolve({ srv, port: srv.address().port }));
  });
}

const RECORDER_CONFIG = {
  followNewTab: false,
  fps: 30,
  videoFrame: { width: W, height: H },
  aspectRatio: "16:9",
  videoCodec: "libx264",
  videoCrf: 20,
  videoPreset: "medium",
  videoBitrate: 5000,
  autopad: { color: "#0a0e14" },
};

async function main() {
  await mkdir(dirname(OUT), { recursive: true });
  const { srv, port } = await serve(HERE);
  const url = `http://127.0.0.1:${port}/index.html`;
  console.log(`[serve] ${url}`);

  const browser = await puppeteer.launch({
    headless: true,
    defaultViewport: { width: W, height: H, deviceScaleFactor: 1 },
    args: [
      `--window-size=${W},${H}`,
      "--hide-scrollbars",
      "--force-color-profile=srgb",
      "--no-sandbox",
      "--disable-dev-shm-usage",
    ],
  });

  try {
    const page = await browser.newPage();
    await page.setViewport({ width: W, height: H, deviceScaleFactor: 1 });

    const recorder = new PuppeteerScreenRecorder(page, RECORDER_CONFIG);
    await page.goto(url, { waitUntil: "networkidle0", timeout: 15000 });
    // fonts settle
    await new Promise(r => setTimeout(r, 400));

    await recorder.start(OUT);
    console.log("[record] started");

    const deadline = Date.now() + 80_000;
    while (Date.now() < deadline) {
      const done = await page.evaluate(() => window.__demoDone === true).catch(() => false);
      if (done) break;
      await new Promise(r => setTimeout(r, 250));
    }
    await new Promise(r => setTimeout(r, 400));

    await recorder.stop();
    console.log(`[record] stopped → ${OUT}`);
  } finally {
    await browser.close();
    srv.close();
  }
}

main().then(() => process.exit(0)).catch((e) => { console.error(e); process.exit(1); });
