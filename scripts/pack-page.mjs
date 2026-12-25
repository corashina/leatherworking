// Puts the game into a folder for a web page that takes only small files.
// Usage: node scripts/pack-page.mjs [folder] [output folder]
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

const PART = 24 << 20;
const [folder = "dist", out = "dist/page"] = process.argv.slice(2);
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
cpSync(`${folder}/leather.js`, `${out}/leather.js`);
cpSync(`${folder}/snippets`, `${out}/snippets`, { recursive: true });

const packed = gzipSync(readFileSync(`${folder}/leather_bg.wasm`), { level: 9 });
const parts = [];
for (let at = 0; at < packed.length; at += PART) {
  parts.push(`game-${parts.length}.bin`);
  writeFileSync(`${out}/${parts.at(-1)}`, packed.subarray(at, at + PART));
}

const marker = '<script type="module">';
const page = readFileSync(`${folder}/index.html`, "utf8");
if (page.split(marker).length !== 2) throw new Error("index.html must have exactly one module script");
const start = `${marker}
      // Loads the parts of the game at the same time, and shows how much is here. The browser gets
      // them in sequence, so it prepares the program while the rest is on its way.
      async function loadGame() {
        let here = 0;
        const answers = await Promise.all(${JSON.stringify(parts)}.map((name) => fetch(name)));
        const failed = answers.find((answer) => !answer.ok);
        if (failed) throw new Error(\`\${failed.url}: \${failed.status}\`);
        const count = new TransformStream({
          transform(chunk, next) {
            here += chunk.length;
            document.getElementById("loading-text").textContent = \`Loading the workshop: \${Math.min(99, Math.round((100 * here) / ${packed.length}))}%\`;
            next.enqueue(chunk);
          },
        });
        // A part does not wait for the parts before it.
        const waiting = answers.map((answer, i) => (i ? answer.blob().then((blob) => blob.stream()) : answer.body));
        waiting.forEach((part) => Promise.resolve(part).catch(() => {}));
        (async () => {
          for (const part of waiting) await (await part).pipeTo(count.writable, { preventClose: true });
          await count.writable.close();
        })().catch((error) => count.writable.abort(error));
        const game = count.readable.pipeThrough(new DecompressionStream("gzip"));
        return new Response(game, { headers: { "content-type": "application/wasm" } });
      }

      // The frame of the page does not permit a usual download. The page has its own.
      const blobs = new Map();
      const address = URL.createObjectURL;
      URL.createObjectURL = (blob) => {
        const url = address.call(URL, blob);
        blobs.set(url, blob);
        return url;
      };
      const click = HTMLAnchorElement.prototype.click;
      HTMLAnchorElement.prototype.click = function () {
        const [data, filename] = [blobs.get(this.href), this.download];
        if (!data || !filename || !globalThis.claude) return click.call(this);
        claude.use("downloads").then((downloads) => downloads?.save({ filename, data })).catch(console.warn);
      };

      globalThis.leatherFiles = { script: "./leather.js" };
      try {
        globalThis.leatherFiles.wasm = await loadGame();
      } catch (error) {
        // The next script shows the message.
        console.error(error);
      }
`;
writeFileSync(`${out}/index.html`, page.replace(marker, () => start));
console.log(`${out}: ${parts.length} parts, ${packed.length} bytes`);
