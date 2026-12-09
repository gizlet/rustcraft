// Drive the release WASM through the same SDK and menus a player uses. All three
// Rust observations are read-only. The two runs start in fresh browser contexts.
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { gameUrl, hostUrl, servePlayer } from "./playtest-player.mjs";

const screens = ["Title", "Worlds", "NewWorld", "Loading", "Playing"];
async function waitScreen(game, name) {
  try {
    await game.waitForFunction(expected => globalThis.Module?._rustcraft_screen?.() === expected,
      screens.indexOf(name), { timeout: 120_000 });
  } catch (error) {
    const state = await game.evaluate(() => ({ screen: globalThis.Module?._rustcraft_screen?.(), status: document.querySelector("#status")?.textContent }));
    throw Error(`Waiting for ${name}, last screen ${screens[state.screen] ?? state.screen}, status ${state.status}`, { cause: error });
  }
}

// Let both the host's requestAnimationFrame input poll and the guest's game loop
// sample the tap before sending another. This also works on slow software WebGL.
async function frames(game, count = 4) {
  await game.evaluate(async n => {
    for (let i = 0; i < n; i++) await new Promise(requestAnimationFrame);
  }, count);
}

async function checkResize(page, game, hosted) {
  const canvasWidth = () => game.locator("canvas").evaluate(c => c.width);
  const oldWidth = await canvasWidth();
  await page.setViewportSize(hosted ? { width: 480, height: 270 } : { width: 392, height: 490 });
  await game.waitForFunction(previous => {
    const c = document.querySelector("canvas");
    const rect = c.getBoundingClientRect();
    const v = window.gizletViewport;
    return c.width !== previous && c.width === v?.pixelWidth && c.height === v.pixelHeight
      && c.width === Math.round(rect.width * devicePixelRatio) && c.height === Math.round(rect.height * devicePixelRatio);
  }, oldWidth);
}

async function checkRenderedWorld(page, game, mode) {
  // Sample the compositor's image between the sky and the hotbar. Reading back
  // the WebGL canvas itself can give a cleared buffer after the frame is presented.
  const path = fileURLToPath(new URL(`../dist/playtest/${mode}.png`, import.meta.url));
  const png = await game.locator("canvas").screenshot({ path });
  const colors = await page.evaluate(async base64 => {
    const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const ctx = new OffscreenCanvas(48, 24).getContext("2d");
    ctx.drawImage(image, image.width * 0.1, image.height * 0.4, image.width * 0.8, image.height * 0.4, 0, 0, 48, 24);
    const { data } = ctx.getImageData(0, 0, 48, 24);
    const palette = new Set();
    for (let i = 0; i < data.length; i += 4) {
      palette.add(((data[i] >> 4) << 8) | ((data[i + 1] >> 4) << 4) | (data[i + 2] >> 4));
    }
    return palette.size;
  }, png.toString("base64"));
  assert.ok(colors > 4, `Playing canvas shows only ${colors} sampled colors`);
}

async function checkInactive(page, game, hosted) {
  const key = hosted ? "gizlet.saves.v1.github.com/gizlet/rustcraft" : "io.gizlet.rustcraft.saves.v1";
  const before = await page.evaluate(k => localStorage.getItem(k), key);
  // Freeze the child's animation callbacks before visibility changes. A real
  // hidden tab can be discarded without the browser ever running another one.
  const stopped = await game.evaluate(() => {
    window.freezeTestFrames(true);
    Object.defineProperty(document, "hidden", { value: true, configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
    return Module._rustcraft_time();
  });
  await page.waitForFunction(([k, old]) => localStorage.getItem(k) !== old, [key, before], { polling: 25 });
  assert.equal(await game.evaluate(() => Module._rustcraft_time()), stopped);
  await game.evaluate(() => {
    delete document.hidden;
    document.dispatchEvent(new Event("visibilitychange"));
    window.freezeTestFrames(false);
  });
  await game.waitForFunction(t => Module._rustcraft_time() > t, stopped);
  if (hosted) {
    // A visible frame must also obey the host's independent active flag.
    await page.evaluate(() => { Object.defineProperty(document, "hidden", { value: true, configurable: true }); });
    await game.waitForFunction(() => !gizletInput.active());
    const paused = await game.evaluate(() => Module._rustcraft_time());
    await frames(game, 12);
    assert.equal(await game.evaluate(() => Module._rustcraft_time()), paused);
    await page.evaluate(() => { delete document.hidden; });
    await game.waitForFunction(t => gizletInput.active() && Module._rustcraft_time() > t, paused);
  }
}

async function play(browser, hosted) {
  const mode = hosted ? "hosted" : "standalone";
  const context = await browser.newContext({
    viewport: hosted ? { width: 640, height: 360 } : { width: 560, height: 700 },
    deviceScaleFactor: hosted ? 1 : 2,
  });
  context.setDefaultTimeout(30_000);
  try {
    await context.addInitScript(() => {
      const raf = window.requestAnimationFrame.bind(window);
      const held = [];
      let frozen = false;
      window.requestAnimationFrame = callback => raf(t => frozen ? held.push(callback) : callback(t));
      window.freezeTestFrames = on => {
        frozen = on;
        if (!on) for (const callback of held.splice(0)) raf(callback);
      };
    });
    await servePlayer(context, hosted);
    let page = await context.newPage();
    const errors = [];
    const report = text => { errors.push(text); console.error(`[${mode}] ${text}`); };
    page.on("pageerror", e => report(e.message));
    page.on("requestfailed", r => report(`${r.url()} ${r.failure()?.errorText}`));
    page.on("response", r => { if (r.status() >= 400) report(`${r.status()} ${r.url()}`); });
    page.on("console", m => {
      const text = m.text();
      // raylib logs shader compile/link failures to stdout or stderr, depending on
      // the build. Driver errors may be warnings (e.g. WebGL: INVALID_OPERATION).
      const badShader = /shader|program link/i.test(text) && /fail|error|not (?:compiled|linked)/i.test(text);
      const badGL = /\b(?:webgl2?|opengl|gl)\b.*(?:\berror\b|invalid_|out_of_memory|context[_ ]lost)/i.test(text);
      if (badShader || badGL || m.type() === "error") report(text);
    });

    async function open(reload = false) {
      if (reload) await page.reload();
      else await page.goto(hosted ? hostUrl : gameUrl);
      // On a host-page reload Chromium creates a fresh frame and WASM instance.
      if (hosted) await page.frameLocator("#game").locator("canvas").waitFor();
      const game = hosted ? page.frame({ url: gameUrl }) : page.mainFrame();
      assert.ok(game, "game frame missing");
      await waitScreen(game, "Title");
      assert.equal(await game.evaluate(() => gizletInput.hosted), hosted);
      if (hosted) {
        assert.equal(await game.evaluate(() => globalThis.origin), "null");
        assert.ok(await game.evaluate(() => {
          try { void localStorage.length; return false; } catch (e) { return e.name === "SecurityError"; }
        }), "sandboxed game has direct access to storage");
        assert.ok(!await game.locator('[data-button="a"]').isVisible(), "guest case is visible inside host");
        assert.ok(await page.evaluate(() => document.hasFocus() && document.activeElement !== document.querySelector("iframe")), "host lost keyboard focus");
      } else {
        await game.locator("canvas").focus();
      }
      return game;
    }
    let game = await open();
    const firstPage = page;
    const firstGame = game;
    // A second player receives its initial saves before either player creates a
    // world. Both host pages use the same persistent store, just like real tabs.
    let secondPage, secondGame;
    if (hosted) {
      page = secondPage = await context.newPage();
      await page.bringToFront();
      secondGame = await open();
      page = firstPage;
      await page.bringToFront();
    }
    async function tap(key) {
      await page.keyboard.press(key);
      await frames(game);
    }

    async function createWorld(seed) {
      await tap("KeyK");
      await waitScreen(game, "NewWorld");
      await tap("ArrowDown"); // Seed
      await tap("KeyK");
      await page.keyboard.type(seed);
      await tap("Enter");
      await tap("ArrowUp");
      await tap("ArrowUp"); // wrap from Name to Create
      await tap("KeyK");
      await waitScreen(game, "Playing");
    }

    await checkResize(page, game, hosted);
    if (hosted) await tap("KeyK");
    else await game.locator('[data-button="a"]').click();
    await waitScreen(game, "Worlds");
    await createWorld("42");
    console.log(`[${mode}] Created and entered a world`);

    const initial = await game.evaluate(() => Module._rustcraft_yaw());
    await page.keyboard.down("ArrowRight");
    try {
      await game.waitForFunction(yaw => Math.abs(Module._rustcraft_yaw() - yaw) > 0.4, initial);
    } finally {
      await page.keyboard.up("ArrowRight");
    }
    await frames(game);
    await checkRenderedWorld(page, game, mode);
    await checkInactive(page, game, hosted);
    if (hosted) {
      page = secondPage;
      game = secondGame;
      await page.bringToFront();
      await tap("KeyK");
      await waitScreen(game, "Worlds");
      await createWorld("9");
      await tap("KeyP");
      await tap("ArrowUp");
      await tap("KeyK");
      await waitScreen(game, "Worlds");
      await secondPage.close();
      page = firstPage;
      game = firstGame;
      await page.bringToFront();
      await frames(game);
    }
    await tap("KeyP"); // Pause
    const saved = await game.evaluate(() => Module._rustcraft_yaw());
    await tap("ArrowUp"); // wrap from Resume to Save and quit
    await tap("KeyK");
    await waitScreen(game, "Worlds");
    await page.waitForFunction(isHosted => isHosted
      ? Object.keys(JSON.parse(localStorage.getItem("gizlet.saves.v1.github.com/gizlet/rustcraft") ?? "{}")).length > 0
      : localStorage.length > 0, hosted);

    game = await open(true);
    await tap("KeyK");
    await waitScreen(game, "Worlds");
    await tap("KeyK"); // select the most recently played world
    await tap("KeyK"); // Continue
    await waitScreen(game, "Playing");
    const resumed = await game.evaluate(() => Module._rustcraft_yaw());
    // Rustcraft saves facing to four decimal places.
    if (!hosted) assert.ok(Math.abs(resumed - saved) < 0.0001, `Expected saved facing ${saved}, resumed with ${resumed}`);
    console.log(`[${mode}] Saved, reloaded and resumed with facing ${resumed.toFixed(4)}`);
    if (hosted) {
      await tap("KeyP");
      await tap("ArrowUp");
      await tap("KeyK");
      await waitScreen(game, "Worlds");
      await tap("ArrowDown"); // second world (wraps to New world if it was lost)
      await tap("KeyK");
      await tap("KeyK");
      await waitScreen(game, "Playing");
      const both = [resumed, await game.evaluate(() => Module._rustcraft_yaw())].sort((a, b) => a - b);
      assert.equal(both[0], 0);
      assert.ok(Math.abs(both[1] - saved) < 0.0001, `Expected both saved facings, got ${both}`);
      console.log("[hosted] Reopened the world created by the other tab");
    }
    assert.deepEqual(errors, []);
  } finally {
    await context.close();
  }
}

const browser = await chromium.launch({ headless: true, args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
try {
  await play(browser, false);
  await play(browser, true);
} finally {
  await browser.close();
}
