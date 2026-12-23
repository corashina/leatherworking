// Checks the one-file build: the robot makes all items of the first screen. Usage: node tests/web/one-file.mjs [file] [folder for pictures]
import { createRequire } from "node:module";
import { mkdirSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
const { chromium } = createRequire(import.meta.url)("playwright");

const [file = "dist/leatherworking.html", out = "test-output"] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
// Mesa draws without a graphics card.
process.env.VK_ICD_FILENAMES ??= "/usr/share/vulkan/icd.d/lvp_icd.json";
const browser = await chromium.launch({ args: [
  "--enable-unsafe-webgpu", "--enable-features=Vulkan,VulkanFromANGLE", "--use-angle=vulkan",
  "--disable-vulkan-surface", "--ignore-gpu-blocklist",
] });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
const errors = [];
page.on("console", (m) => m.type() === "error" && errors.push(m.text().slice(0, 300)));
page.on("pageerror", (e) => errors.push(e.message));
let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(ok ? "PASS" : "FAIL", name, detail);
  if (!ok) failed++;
};
const state = () => page.evaluate(() => ({ ...document.body.dataset }));
const act = async (command) => {
  await page.evaluate((c) => { document.body.dataset.do = c; }, command);
  await page.waitForFunction(() => !("do" in document.body.dataset) && document.body.dataset.busy !== "true", null, { timeout: 240_000, polling: 100 });
  await page.waitForTimeout(400);
};
const picture = async (name) => {
  const address = await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => {
    requestAnimationFrame(() => done(document.getElementById("game").toDataURL()));
  })));
  writeFileSync(`${out}/${name}.png`, Buffer.from(address.split(",")[1], "base64"));
};

await page.goto(`${pathToFileURL(file).href}?test=1`);
await page.waitForSelector('body[data-ready="true"]', { state: "attached", timeout: 170_000 });
await act("scene off");
await picture("one-file-choose");
const items = [
  ["key_fob", "pull_up"], ["bookmark", "veg_tan"], ["card_holder", "carpincho"], ["coin_pouch", "pull_up"],
  ["glasses_case", "veg_tan"], ["passport_cover", "carpincho"], ["folding_wallet", "veg_tan"],
  ["clutch", "carpincho"], ["zip_wallet", "pull_up"], ["cable_wrap", "pull_up"], ["luggage_tag", "veg_tan"],
  ["mate_cup_cover", "carpincho"], ["belt", "veg_tan"], ["notebook_cover", "pull_up"], ["watch_strap", "pull_up"],
  ["dog_collar", "bridle"], ["knife_sheath", "veg_tan"], ["rawhide_key_ring", "rawhide"], ["shoulder_bag", "goatskin"],
  ["tote", "pebbled_cowhide"], ["flap_purse", "calfskin"], ["travel_bag", "water_buffalo"], ["satchel", "veg_tan"],
  ["backpack", "nubuck"], ["gloves", "lambskin_nappa"], ["ankle_boots", "calfskin"], ["vest", "suede_split"],
  ["jacket", "garment_cowhide"], ["coaster", "sole_leather"], ["polishing_mitt", "shearling"],
  ["tassel", "goatskin"], ["valet_tray", "veg_tan"], ["drawstring_pouch", "suede_split"], ["phone_sleeve", "calfskin"],
  ["braided_bracelet", "veg_tan"], ["dog_lead", "bridle"], ["tool_roll", "pull_up"], ["belt_pouch", "veg_tan"],
  ["apron", "pull_up"],
  ["hat", "veg_tan"],
];
// `ONLY=vest,jacket` makes only these items. All 40 items need about 21 minutes.
const only = process.env.ONLY?.split(",");
for (const [item, leather] of items.filter(([item]) => !only || only.includes(item))) {
  await act(`start ${item} ${leather}`);
  await act("play_to end");
  const { step, place, scores } = await state();
  const quality = JSON.parse(scores || "{}").quality;
  if (process.env.SCENE === item) {
    // `SCENE=key_fob` makes a picture of the finished item. This is slow.
    await act("scene on");
    await page.waitForTimeout(8000);
    await picture(`one-file-${item}`);
    await act("scene off");
  }
  check(`${item} in ${leather}`, step === "done" && place === "result" && quality >= 90, `${step} ${place} ${quality}`);
}
// The exercises, with small errors. `EXERCISES=holes,stitch` makes pictures of these. This is slow.
const exercises = ["straight_cut", "round_cut", "stitch_line", "holes", "stitch", "round_holes", "skive", "edge", "dye", "letters"];
const shown = process.env.EXERCISES?.split(",") ?? [];
for (const name of exercises) {
  await act(`exercise practice_${name}`);
  await act("play_to end 0.4 0.8");
  const { step, place, scores } = await state();
  if (shown.includes(name)) {
    await act("scene on");
    await page.waitForTimeout(8000);
    await picture(`one-file-exercise-${name}`);
    await act("scene off");
  }
  check(`exercise ${name}`, step === "done" && place === "result", `${step} ${place} ${JSON.parse(scores || "{}").quality}`);
}
await act("go exercises");
await picture("one-file-exercises");
await act("go shelf");
await picture("one-file-shelf");
check("no errors", !errors.length, errors.join(" | ").slice(0, 600));
await browser.close();
process.exit(failed ? 1 : 0);
