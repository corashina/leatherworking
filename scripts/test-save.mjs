// Tests the saved game in a real browser, with a browser restart.
// It needs Playwright and wasm-bindgen. Usage: node scripts/test-save.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { serve } from "./serve.mjs";

const { chromium } = createRequire(import.meta.url)("playwright");
const root = fileURLToPath(new URL("..", import.meta.url));
const run = (program, ...args) => execFileSync(program, args, { cwd: root, stdio: "inherit" });

const target = process.env.CARGO_TARGET_DIR ?? join(root, "target");
const wasm = "wasm32-unknown-unknown";
run("cargo", "build", "-p", "shop", "--example", "save_page", "--target", wasm);

const temp = await mkdtemp(join(tmpdir(), "save-test-"));
const site = join(temp, "site");
run("wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", site, `${target}/${wasm}/debug/examples/save_page.wasm`);
await writeFile(join(site, "index.html"), "<!doctype html><title>Save test</title>");
const server = await serve(site);

/** Starts the browser with the same profile, so the storage stays. */
const browser = () => chromium.launchPersistentContext(join(temp, "profile"));

async function open(context) {
  const page = await context.newPage();
  await page.goto(server.url);
  await page.evaluate(async () => {
    const { default: init, Page } = await import("./save_page.js");
    await init();
    window.game = await Page.load();
  });
  return page;
}
const coins = (page) => page.evaluate(() => game.coins());

try {
  let context = await browser();
  let page = await open(context);
  assert.equal(await coins(page), 50, "a new game");
  // 12 MB is more than `localStorage` permits.
  await page.evaluate(async () => {
    game.earn();
    game.set_part("settings", "half speed");
    game.set_part("photo/1", "x".repeat(12_000_000));
    await game.write();
    game.earn();
    game.set_part("temporary", "1");
    await game.write();
    game.remove_part("temporary");
    await game.write();
  });
  const earned = await coins(page);
  assert.ok(earned > 60);
  await context.close();

  context = await browser();
  page = await open(context);
  assert.equal(await coins(page), earned, "the coins stay after a restart");
  const parts = await page.evaluate(() =>
    ["settings", "photo/1", "temporary"].map((name) => game.part(name)?.length),
  );
  assert.deepEqual(parts, [10, 12_000_000, undefined], "the parts stay after a restart");

  // Two tabs: the second write must not destroy the first.
  const other = await open(context);
  await other.evaluate(() => (game.earn(), game.write()));
  const conflict = await page.evaluate(() => (game.earn(), game.write().catch(String)));
  assert.match(conflict, /different tab/);
  page = await open(context);
  assert.equal(await coins(page), await coins(other), "the newer save stays");

  // Export, then import in an empty browser.
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.evaluate(() => game.export()),
  ]);
  assert.equal(download.suggestedFilename(), "test-save.json");
  const file = join(temp, "test-save.json");
  await download.saveAs(file);
  const saved = await coins(page);
  await context.close();
  await rm(join(temp, "profile"), { recursive: true });

  context = await browser();
  page = await open(context);
  assert.equal(await coins(page), 50, "an empty browser");
  const pick = async (path) => {
    const [chooser] = await Promise.all([
      page.waitForEvent("filechooser"),
      page.evaluate(() => void (window.picked = game.import().catch(String))),
    ]);
    await chooser.setFiles(path);
    return page.evaluate(() => window.picked);
  };
  await writeFile(join(temp, "bad.json"), "{}");
  assert.match(await pick(join(temp, "bad.json")), /not a save/);
  assert.equal(await coins(page), 50, "a bad file changes nothing");
  assert.equal(await pick(file), true);
  await page.evaluate(() => game.write());
  page = await open(context);
  assert.equal(await coins(page), saved, "the imported game is in the browser");
  await context.close();
  assert.ok((await readFile(file, "utf8")).includes("leatherworking-save"));
  console.log("The saved game works in the browser.");
} finally {
  server.close();
  await rm(temp, { recursive: true, force: true });
}
