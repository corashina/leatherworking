// Plays the leather sample with the real mouse. Usage: node tests/web/stage0.mjs [folder or address] [case...]
// Cases: good, careless, faults, nogpu. Without a case, all cases run.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { serve } from "../../scripts/serve.mjs";
const { chromium } = createRequire(import.meta.url)("playwright");

const [target = "dist", ...wanted] = process.argv.slice(2);
const site = /^(https?|file):/.test(target) ? { url: target, close() {} } : await serve(target);
const out = "test-output";
mkdirSync(out, { recursive: true });
// Software drawing, because the test computer has no graphics card.
const args = process.env.GPU ? [] : [
  "--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader", "--enable-features=Vulkan",
  "--use-vulkan=swiftshader", "--use-angle=swiftshader",
];
const size = { width: 320, height: 180 };
let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(ok ? "PASS" : "FAIL", name, detail);
  if (!ok) failed++;
};

/** The start camera of the game: at (0, 9, 6) cm, looks at 0, 45 degrees high. Gives the pixel for a place on the leather, in mm. */
function pixel(x, y, view = size) {
  const eye = [0, 9, 6], length = Math.hypot(9, 6);
  const forward = [0, -9 / length, -6 / length], up = [0, 6 / length, -9 / length];
  const d = [x / 10 - eye[0], 0.2 - eye[1], -y / 10 - eye[2]];
  const depth = d[1] * forward[1] + d[2] * forward[2];
  const scale = view.height / 2 / Math.tan(Math.PI / 8) / depth;
  return [view.width / 2 + d[0] * scale, view.height / 2 - (d[1] * up[1] + d[2] * up[2]) * scale];
}
/** The sample cut line: a soft curve from (-40, -20) to (40, -20), 2 mm high at the centre. */
const lineY = (x) => -20 + 2 * Math.cos((Math.PI * x) / 80);

async function open(browser) {
  const page = await browser.newPage({ viewport: size });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  const start = Date.now();
  await page.goto(site.url);
  await page.waitForSelector('body[data-ready="true"]', { state: "attached", timeout: 120_000 });
  console.log("ready after", Date.now() - start, "ms");
  const state = () => page.evaluate(() => ({ ...document.body.dataset }));
  const frames = (n) => page.evaluate((n) => new Promise((done) => {
    const next = () => (n-- > 0 ? requestAnimationFrame(next) : done());
    next();
  }), n);
  const shot = (name) => page.screenshot({ path: `${out}/${name}.png` });
  return { page, errors, state, frames, shot };
}

async function cut({ page, frames }, from, to, error = () => 0) {
  await page.mouse.move(...pixel(from, lineY(from) + error(from)));
  await frames(3);
  await page.mouse.down();
  await frames(2);
  for (let x = from; x <= to; x += 2) {
    await page.mouse.move(...pixel(x, lineY(x) + error(x)));
    await frames(1);
  }
  await frames(2);
  await page.mouse.up();
  await frames(3);
}

const cases = {
  async good(browser) {
    const game = await open(browser);
    await game.shot("1-start");
    await cut(game, -40, 41);
    let state = await game.state();
    check("cut ends", state.step === "punch", JSON.stringify(state));
    await game.shot("2-cut");
    const good = Number(state.scoreCut);
    check("exact cut scores 80 or more", good >= 80, String(good));
    const { page, frames } = game;
    for (let i = 0; i < 18; i++) {
      const x = -34 + 4 * i * (68 / 68.2);
      await page.mouse.move(...pixel(x, lineY(x) + 4));
      await frames(1);
      await page.mouse.down();
      await page.waitForTimeout(650);
      await page.mouse.up();
      await frames(1);
    }
    state = await game.state();
    check("18 holes", state.holes === "18" && state.step === "stitch", JSON.stringify(state));
    await game.shot("3-holes");
    for (let i = 1; i < 18; i++) {
      const x = -34 + 4 * i * (68 / 68.2);
      await page.mouse.move(...pixel(x, lineY(x) + 4));
      await frames(1);
      await page.mouse.down();
      await frames(1);
      await page.mouse.move(...pixel(x, lineY(x) + 19));
      await frames(1);
      await page.mouse.up();
      await frames(1);
    }
    state = await game.state();
    check("17 stitches", state.stitches === "17" && state.step === "done", JSON.stringify(state));
    await game.shot("4-done");
    check("no errors", !game.errors.length, game.errors.join(" | ").slice(0, 600));
    await page.close();
  },
  async careless(browser) {
    const game = await open(browser);
    await cut(game, -40, 41, (x) => (Math.abs(x) < 36 ? 2 * Math.sin(x / 4) : 0));
    const state = await game.state();
    check("careless cut ends", state.step === "punch", JSON.stringify(state));
    check("careless cut scores 65 or less", Number(state.scoreCut) <= 65, state.scoreCut);
    await game.shot("5-careless");
    await game.page.close();
  },
  async faults(browser) {
    const game = await open(browser);
    await cut(game, -40, 0);
    let state = await game.state();
    check("a half cut stays", state.step === "cut" && Number(state.cut) > 10, state.cut);
    await game.page.mouse.move(...pixel(0, lineY(0)));
    await game.page.mouse.down();
    await game.page.mouse.move(-50, 900);
    await game.frames(3);
    await game.page.mouse.up();
    await game.page.setViewportSize({ width: 360, height: 300 });
    await game.frames(4);
    await game.shot("6-resized");
    await game.page.setViewportSize(size);
    await game.frames(4);
    state = await game.state();
    check("a drag outside does not end the cut", state.step === "cut", state.step);
    for (let i = 0; i < 60; i++) { await game.page.mouse.down(); await game.page.mouse.up(); }
    await cut(game, -2, 41);
    state = await game.state();
    check("the cut continues to its end", state.step === "punch", JSON.stringify(state));
    check("no errors", !game.errors.length, game.errors.join(" | ").slice(0, 600));
    await game.page.close();
  },
  async nogpu(browser) {
    const page = await browser.newPage({ viewport: size });
    await page.addInitScript(() => Object.defineProperty(Navigator.prototype, "gpu", { get: () => undefined }));
    await page.goto(site.url);
    const text = page.locator("#no-webgpu");
    await text.waitFor({ state: "visible", timeout: 10_000 });
    check("message without WebGPU", (await text.innerText()) === "This game needs WebGPU. Use a current version of Chrome or Edge.");
    await page.close();
  },
};

for (const name of wanted.length ? wanted : Object.keys(cases)) {
  console.log(`-- ${name}`);
  const browser = await chromium.launch({ args });
  await cases[name](browser).catch((e) => check(name, false, e.message.slice(0, 400)));
  await browser.close();
}
site.close();
process.exit(failed ? 1 : 0);
