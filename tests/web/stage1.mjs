// Plays the first three items in a browser. Usage: node tests/web/stage1.mjs [folder or address] [case...]
// Cases: start, items, photo, restart, careless, mouse, controls, places, shop, sold, orders, wishes. Without a case, all cases run.
// `crates/app/src/test_hook.rs` describes the commands. Software drawing is slow, so run one test at a time.
import { createRequire } from "node:module";
import { mkdirSync, writeFileSync } from "node:fs";
import { serve } from "../../scripts/serve.mjs";
const { chromium } = createRequire(import.meta.url)("playwright");

const [target = "dist", ...wanted] = process.argv.slice(2);
const site = /^(https?|file):/.test(target) ? { url: target, close() {} } : await serve(target);
const out = process.env.SHOTS ?? "test-output";
mkdirSync(out, { recursive: true });
// Mesa draws without a graphics card. Chrome's own software driver is 10 times slower.
process.env.VK_ICD_FILENAMES ??= process.env.GPU ? "" : "/usr/share/vulkan/icd.d/lvp_icd.json";
const args = process.env.GPU ? [] : [
  "--enable-unsafe-webgpu", "--enable-features=Vulkan,VulkanFromANGLE", "--use-angle=vulkan",
  "--disable-vulkan-surface", "--ignore-gpu-blocklist",
];
const [width, height] = (process.env.SIZE ?? "1280x720").split("x").map(Number);
let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(ok ? "PASS" : "FAIL", name, detail);
  if (!ok) failed++;
};

async function open(context, more = "") {
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  const start = Date.now();
  await page.goto(`${site.url}?test=1${more}`);
  await page.waitForSelector('body[data-ready="true"]', { state: "attached", timeout: 420_000 });
  console.log("ready after", Date.now() - start, "ms");
  const state = () => page.evaluate(() => ({ ...document.body.dataset }));
  const until = (test, arg) => page.waitForFunction(test, arg, { timeout: 420_000, polling: 100 });
  /** Does one test command and waits for its end. */
  const act = async (command) => {
    await page.evaluate((c) => { document.body.dataset.do = c; }, command);
    await until(() => !("do" in document.body.dataset) && document.body.dataset.busy !== "true");
    await frames(2);
  };
  const frames = (n) => page.evaluate((n) => new Promise((done) => {
    const next = () => (n-- > 0 ? requestAnimationFrame(next) : done());
    next();
  }), n);
  /** The canvas has all of the game. A normal screenshot waits too long in software drawing. */
  const picture = async (name) => {
    const address = await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => {
      requestAnimationFrame(() => done(document.getElementById("game").toDataURL()));
    })));
    writeFileSync(`${out}/${name}.png`, Buffer.from(address.split(",")[1], "base64"));
  };
  /** Draws the 3D scene only for the picture. */
  const shot = async (name) => {
    await act("scene on");
    await frames(2);
    await picture(name);
    await act("scene off");
  };
  /** Waits until the camera is still. */
  const settle = async () => {
    await page.waitForTimeout(1200);
    await frames(2);
  };
  await act("scene off");
  const noErrors = () => check("no errors", !errors.length, errors.join(" | ").slice(0, 600));
  return { page, state, until, act, frames, settle, shot, noErrors };
}

/** A real mouse and real keys at the bench. */
function hand(game) {
  const { page, frames } = game;
  const progress = async () => Number((await game.state()).progress);
  const aim = async () => {
    await game.act("aim");
    return JSON.parse((await game.state()).aim);
  };
  const press = async (point, work) => {
    await page.mouse.move(...point);
    await frames(2);
    await page.mouse.down();
    await work();
    await page.mouse.up();
    await frames(3);
  };
  const drag = (points, still = 1) => press(points[0], async () => {
    await frames(still);
    for (const point of points.slice(1)) {
      await page.mouse.move(...point);
      await frames(1);
    }
  });
  const hit = (point) => press(point, () => page.waitForTimeout(500));
  const key = async (name, ms = 60) => {
    await page.keyboard.down(name);
    await page.waitForTimeout(ms);
    await frames(1);
    await page.keyboard.up(name);
    await game.settle();
  };
  /** Takes the correct tool for this step. */
  const take = async () => {
    await game.act(`tool ${(await game.state()).tool}`);
    await frames(2);
  };
  const rises = async (name, work) => {
    const before = await progress();
    await work();
    const after = await progress();
    check(name, after > before, `${before} ${after}`);
  };
  return { aim, drag, hit, key, rises, take };
}

/** Clicks a button that the player sees. `label` is the start of its name. */
async function press(game, label) {
  await game.act("screen");
  const { buttons } = JSON.parse((await game.state()).screen);
  const found = buttons.find(([name, , , enabled]) => enabled && name.startsWith(label));
  if (!found) throw new Error(`no button ${label}: ${buttons.map(([name]) => name).join(", ")}`);
  const [, x, y] = found;
  await game.page.mouse.move(x, y);
  await game.frames(2);
  await game.page.mouse.down();
  await game.frames(2);
  await game.page.mouse.up();
  await game.frames(3);
}

/** Opens the second group. The customers come then. */
/** The shop without the 3D picture. It is much faster, and the orders are only on the screens. */
async function openFlat(context) {
  const game = await open(context, "&shop=1");
  await game.act("scene off");
  return game;
}

async function sellTwo(game) {
  for (let n = 0; n < 2; n++) {
    await game.act("start key_fob veg_tan/scrap");
    await game.act("play_to end 0.5 1.1");
    await game.act("sell");
  }
}

const cases = {
  async start(context) {
    const game = await open(context);
    let state = await game.state();
    check("the game starts on the first screen", state.place === "choose" || state.place === "shelf", state.place);
    await game.shot("1-choose");
    await game.act("start key_fob veg_tan");
    state = await game.state();
    check("the bench opens", state.place === "bench" && state.item === "key_fob", JSON.stringify(state));
    await game.shot("1-bench");
    game.noErrors();
  },
  async items(context) {
    const game = await open(context);
    for (const [item, leather] of [["key_fob", "veg_tan"], ["card_holder", "pull_up"], ["folding_wallet", "carpincho"]]) {
      await game.act(`start ${item} ${leather}`);
      await game.act("play_to end");
      const state = await game.state();
      check(`${item} is finished`, state.step === "done" || state.place === "result", JSON.stringify(state));
      await game.shot(`2-${item}`);
    }
    await game.act("go shelf");
    await game.shot("2-shelf");
    game.noErrors();
  },
  /** Turns the view, saves a photo and opens the shelf with the item. */
  async photo(context) {
    const game = await open(context);
    const { page } = game;
    await game.act("start key_fob veg_tan");
    await game.act("play_to end");
    await game.act("go photo");
    check("the photo mode opens", (await game.state()).place === "photo");
    await game.shot("6-photo");
    await page.mouse.move(width * 0.3, height * 0.5);
    await page.mouse.down();
    await game.frames(1);
    await page.mouse.move(width * 0.3 - 160, height * 0.5 - 40);
    await game.frames(2);
    await page.mouse.up();
    await game.act("scene on");
    // The main button is at the lower left corner of the sheet.
    const scale = Math.min(width / 1280, height / 720);
    const file = page.waitForEvent("download", { timeout: 480_000 });
    // A press must last longer than one frame.
    await page.mouse.move(width - (452 - 90) * scale, height - 50 * scale);
    await page.mouse.down();
    await game.frames(2);
    await page.mouse.up();
    const download = await file;
    check("the photo is a file", /^key-fob-quality-\d+\.png$/.test(download.suggestedFilename()), download.suggestedFilename());
    await download.saveAs(`${out}/6-saved.png`);
    await game.act("scene off");
    await page.keyboard.press("Escape");
    await game.frames(2);
    check("Escape goes back", (await game.state()).place === "result");
    await game.shot("6-result");
    await game.act("go shelf");
    await game.act("scene on");
    await game.frames(4);
    await game.shot("6-shelf");
    game.noErrors();
  },
  async restart(context) {
    let game = await open(context);
    await game.act("start card_holder veg_tan");
    await game.act("play_to punch_rim");
    const before = await game.state();
    await game.page.waitForTimeout(1500);
    await game.page.close();
    game = await open(context);
    await game.act("start card_holder veg_tan");
    const after = await game.state();
    check("the work continues", after.step === before.step && after.progress === before.progress, `${before.step} ${after.step}`);
    await game.shot("3-restart");
    game.noErrors();
  },
  async careless(context) {
    const game = await open(context);
    const quality = [];
    for (const [leather, player] of [["veg_tan", "0 1"], ["pull_up", "1.2 0.7"]]) {
      await game.act(`start card_holder ${leather}`);
      await game.act(`play_to end ${player}`);
      quality.push(JSON.parse((await game.state()).scores || "{}").quality);
      await game.shot(`4-${leather}`);
    }
    check("a careless item has less quality", quality[0] > quality[1] + 20, quality.join(" "));
    game.noErrors();
  },
  /** Finds the ring of the first cut with the real mouse, and cuts some of the line. */
  async mouse(context) {
    const game = await open(context);
    await game.act("start key_fob veg_tan");
    await game.act("play");
    await game.act("next");
    const { step } = await game.state();
    await game.shot("5-before");
    const { page } = game;
    await page.mouse.move(width / 2, height / 2);
    await page.mouse.down();
    for (let i = 0; i < 12; i++) {
      await page.mouse.move(width / 2 + i * 12, height / 2);
      await game.frames(1);
    }
    await page.mouse.up();
    await game.frames(3);
    const state = await game.state();
    check("the step stays open", state.step === step, state.step);
    await game.shot("5-after");
    game.noErrors();
  },
  /** Works at different places of a line, and moves the view with the keys. */
  async controls(context) {
    const game = await open(context);
    const { aim, drag, key, rises, take } = hand(game);
    await game.act("start card_holder carpincho");
    await game.act("play");
    await game.act("next");
    await take();
    await game.settle();
    await game.shot("8-line");
    const [line] = await aim();
    const part = (from, to) => line.slice(Math.floor(line.length * from), Math.floor(line.length * to));
    check("the bar is not in front of the line", line.every(([, y]) => y < height * 0.87), `${line[0]}`);
    await rises("the work starts in the middle of the line", () => drag(part(0.5, 0.65)));
    await rises("it goes on in the other direction", () => drag(part(0.2, 0.35).reverse()));
    await game.shot("8-parts");
    const first = async () => (await aim())[0][0];
    const usual = await first();
    await key("d", 300);
    const moved = await first();
    check("D moves the view to the right", moved[0] < usual[0] - 20, `${usual} ${moved}`);
    await key("ArrowLeft", 300);
    const back = await first();
    check("the left arrow moves it back", back[0] > moved[0] + 20, `${moved} ${back}`);
    await key("c");
    await game.shot("8-key-c");
    await key(" ");
    await key(" ");
    const [x, y] = await first();
    check("Space goes back to the work", x > 0 && x < width && y > 0 && y < height * 0.87, `${x} ${y}`);
    game.noErrors();
  },
  /** Makes holes and a stitch at different places of a seam. */
  async places(context) {
    const game = await open(context);
    const { aim, drag, hit, rises, take } = hand(game);
    await game.act("start card_holder veg_tan");
    await game.act("play_to punch_rim");
    await game.settle();
    await take();
    const holes = await aim();
    for (const i of [Math.floor(holes.length / 2), 1]) {
      await rises(`hit ${i} of ${holes.length}`, () => hit(holes[i][0]));
    }
    await game.shot("9-holes");
    await game.act("play_to stitch_rim");
    await game.settle();
    await take();
    await rises("a stitch", async () => drag((await aim())[0], 3));
    await game.shot("9-stitch");
    game.noErrors();
  },
  /** A sold item is not on the shelf. The button on the shelf opens the list with it. */
  async sold(context) {
    const game = await open(context, "&shop=1");
    await game.act("start key_fob veg_tan/scrap");
    await game.act("play_to end 0.5 1.1");
    await game.act("sell");
    await game.act("start key_fob veg_tan/scrap");
    await game.act("play_to end 0.5 1.1");
    await game.act("go shelf");
    await game.shot("10-shelf");
    await press(game, "Sold");
    await game.shot("10-sold");
    await game.page.keyboard.press("Escape");
    await game.frames(2);
    check("Escape closes only the list", (await game.state()).place === "shelf");
    game.noErrors();
  },
  /** Earns coins, buys a tool, sells with the shop, and finds all of it after a restart. */
  async shop(context) {
    let game = await open(context, "&shop=1");
    const coins = async () => Number((await game.state()).coins);
    check("the player starts with 50 coins", (await coins()) === 50);
    await game.shot("6-choose");
    for (const n of [1, 2]) {
      await game.act("start key_fob veg_tan/scrap");
      if (n === 2) await game.shot("6-used-sheet");
      await game.act("play_to end 0.5 1.1");
      if (n === 1) await game.shot("6-result");
      const before = await coins();
      await game.act("sell");
      check(`key fob ${n} is sold`, (await coins()) > before, `${before} ${await coins()}`);
    }
    await game.act("go shop");
    await game.shot("6-shop");
    const before = await coins();
    await game.act("buy tool/craft_knife/good");
    check("a good knife costs 15 coins", (await coins()) === before - 15);
    await game.act("start key_fob veg_tan/scrap");
    await game.act("play_to cut");
    await game.shot("6-good-knife");
    await game.act("go choose");
    await game.shot("6-continue");
    const old = await game.state();
    await game.page.waitForTimeout(1500);
    await game.page.close();
    game = await open(context, "&shop=1");
    check("the coins stay after a restart", (await coins()) === Number(old.coins));
    await game.act("practice folding_wallet carpincho");
    check("practice opens a locked item", (await game.state()).item === "folding_wallet");
    game.noErrors();
  },
  /** Makes the item of an order with the buttons on the screen, and gives it to the customer. */
  async orders(context) {
    let game = await openFlat(context);
    await sellTwo(game);
    await game.act("go orders");
    await game.shot("7-orders");
    // The first orders have the ids 1, 2 and 3. A new game has only free scrap, so refuse the others.
    let order = 0;
    do {
      if (order) await game.act(`refuse_order ${order}`);
      await game.act(`make_order ${++order}`);
      await press(game, "Start work");
    } while ((await game.state()).place !== "bench" && order < 15);
    let state = await game.state();
    check("an order opens the bench", state.place === "bench", `order ${order}, ${state.item}`);
    await game.shot("7-bench");
    const { item } = state;
    await game.act("go choose");
    await game.shot("7-choose");
    await game.page.waitForTimeout(1500);
    await game.page.close();
    game = await openFlat(context);
    await game.act(`make_order ${order}`);
    await press(game, "Continue work");
    state = await game.state();
    check("the order stays after a restart", state.item === item && state.place === "bench", JSON.stringify(state));
    await game.act("play_to end 0.5 1.1");
    await game.shot("7-result");
    const before = Number((await game.state()).coins);
    await press(game, "Give");
    state = await game.state();
    check("the customer pays", state.place === "result" && Number(state.coins) > before, `${before} ${state.coins}`);
    await game.shot("7-thanks");
    game.noErrors();
  },
  /** Finds an order with a design, and makes it exactly as the customer wants. */
  async wishes(context) {
    const game = await openFlat(context);
    let wishes = {}, id = 0, item = "";
    // A new game has only free scrap of veg-tan.
    const suits = () => wishes.design && wishes.leather === "veg_tan" && !wishes.grade;
    while (!suits() && id < 150) {
      if (id) await game.act(`refuse_order ${id}`);
      await game.act(`make_order ${++id}`);
      const order = JSON.parse((await game.state()).order || "{}");
      wishes = Object.assign({}, ...(order.wishes ?? []));
      item = order.item;
    }
    check("a customer wants a design", suits(), `order ${id}, ${item}, ${JSON.stringify(wishes)}`);
    await game.shot("8-choose");
    // After the search, because the second group brings orders for tools that the player does not have.
    await sellTwo(game);
    await game.act(`start ${item} veg_tan/scrap`);
    await game.act("play_to decorate");
    await game.shot("8-design");
    await game.act(`design ${wishes.design}`);
    await game.shot("8-selected");
    if (wishes.color) {
      // At tier 1, an item in veg-tan has only dye and rivets.
      const [use, color] = wishes.color;
      await game.act(`play_to ${use === "dye" ? "dye" : "rivets"}`);
      await game.act(`color ${color}`);
    }
    await game.act("play_to end 0.3 1");
    await game.shot("8-result");
    const before = Number((await game.state()).coins);
    await press(game, "Give");
    const state = await game.state();
    check("the customer pays for the design", state.place === "result" && Number(state.coins) > before, `${before} ${state.coins}`);
    await game.shot("8-thanks");
    game.noErrors();
  },
};

for (const name of wanted.length ? wanted : Object.keys(cases)) {
  console.log(`-- ${name}`);
  const browser = await chromium.launch({ args });
  const context = await browser.newContext({ viewport: { width, height } });
  await cases[name](context).catch((e) => check(name, false, e.message.slice(0, 400)));
  await browser.close();
}
site.close();
process.exit(failed ? 1 : 0);
