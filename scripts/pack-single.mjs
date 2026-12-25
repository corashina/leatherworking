// Puts the game into one HTML file that opens without a server.
// Usage: node scripts/pack-single.mjs [folder] [file]
import { readFileSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

const [folder = "dist", file = `${folder}/leatherworking.html`] = process.argv.slice(2);
const base64 = (bytes) => gzipSync(bytes, { level: 9 }).toString("base64");
const page = readFileSync(`${folder}/index.html`, "utf8");
const marker = '<script type="module">';
if (page.split(marker).length !== 2) throw new Error("index.html must have exactly one module script");

// A script from `snippets` becomes a part of the main script. It must not have imports.
const script = readFileSync(`${folder}/leather.js`, "utf8").replace(/from (['"])\.\/(snippets\/[^'"]+)\1/g, (_, quote, name) => {
  const text = readFileSync(`${folder}/${name}`);
  if (/^import /m.test(text.toString())) throw new Error(`${name} must not have imports`);
  return `from "data:text/javascript;base64,${text.toString("base64")}"`;
});
if (/(from|import)\s*\(?["']\.\/snippets\//.test(script)) throw new Error("A script from snippets is not in the file");

const files = `<script id="packed-script" type="text/plain">${base64(script)}</script>
    <script id="packed-wasm" type="text/plain">${base64(readFileSync(`${folder}/leather_bg.wasm`))}</script>
    ${marker}
      const unpack = async (id) => {
        const bytes = Uint8Array.from(atob(document.getElementById(id).textContent), (c) => c.charCodeAt(0));
        return new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
      };
      globalThis.leatherFiles = {
        script: URL.createObjectURL(new Blob([await unpack("packed-script")], { type: "text/javascript" })),
        wasm: await unpack("packed-wasm"),
      };
`;
writeFileSync(file, page.replace(marker, () => files));
console.log(`${file}: ${readFileSync(file).length} bytes`);
