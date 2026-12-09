// Serve the built package and the pinned gizlet-input SDK to headless Chromium through
// Playwright. Both host and guest have the same URL origin, as on gizlet.io. Chromium
// applies the response CSP and the iframe sandbox, giving the guest an opaque origin.
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";

const origin = "https://player.test";
const player = "/play/github.com/gizlet/rustcraft";
const cartridge = `${player}/v1.0.0-test/`;
export const hostUrl = origin + player;
export const gameUrl = origin + cartridge + "index.html";
const dist = fileURLToPath(new URL("../dist/web/", import.meta.url));
// gizlet/gizlet src/play.ts, pageCsp(). 'self' would refer to the guest's opaque origin.
const csp = `sandbox allow-scripts allow-pointer-lock; default-src ${origin} data: blob:; script-src ${origin} blob: 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; style-src ${origin} 'unsafe-inline'; base-uri 'none'; form-action 'none'`;
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".png": "image/png", ".json": "application/json" };

const hostHTML = `<!doctype html><meta charset="utf-8"><title>Rustcraft player fixture</title>
<style>html, body { margin: 0; height: 100%; } iframe { display: block; border: 0; width: 100%; height: 100%; }</style>
<iframe id="game" tabindex="-1" sandbox="allow-scripts allow-pointer-lock"></iframe>
<script type="module">
import { connectFrame } from '/sdk/input/1.js';
const key = 'gizlet.saves.v1.github.com/gizlet/rustcraft';
const load = () => JSON.parse(localStorage.getItem(key) || '{}');
const frame = document.getElementById('game');
connectFrame(frame, { storage: { load, save(k, v) {
  const saves = load();
  if (v === null) delete saves[k]; else saves[k] = v;
  localStorage.setItem(key, JSON.stringify(saves));
} } });
frame.src = ${JSON.stringify(gameUrl)};
</script>`;

export async function servePlayer(context, hosted) {
  const sdk = process.env.GIZLET_INPUT_SDK;
  if (!sdk) throw Error("Set GIZLET_INPUT_SDK to the device-input web/src directory, or run ./scripts/dev.sh test-web");
  // Fail before opening a page if the build or the SDK is absent.
  await Promise.all([readFile(join(sdk, "index.js")), readFile(join(dist, "index.html"))]);
  await context.route("**/*", async route => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    if (url.origin !== origin) return route.abort("blockedbyclient");
    if (hosted && path === player) return route.fulfill({ contentType: "text/html", body: hostHTML });
    if (path === "/favicon.ico") return route.fulfill({ status: 204 });
    const sdkFile = /^\/sdk\/input\/([\w-]+\.js)$/.exec(path)?.[1];
    const file = sdkFile === "1.js" ? "index.js" : sdkFile ?? path.slice(cartridge.length);
    if ((!sdkFile && !path.startsWith(cartridge)) || !file.split("/").every(s => /^[\w-][\w.-]*$/.test(s))) {
      return route.fulfill({ status: 404 });
    }
    const headers = {
      "access-control-allow-origin": "*",
      "cross-origin-resource-policy": "cross-origin",
      "x-content-type-options": "nosniff",
    };
    if (hosted && !sdkFile) headers["content-security-policy"] = csp;
    try {
      const body = await readFile(join(sdkFile ? sdk : dist, file));
      return route.fulfill({ headers, body, contentType: types[extname(file)] ?? "application/octet-stream" });
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      return route.fulfill({ status: 404 });
    }
  });
}
