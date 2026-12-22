// Puts the game into one HTML file that opens without a server.
// Usage: node scripts/pack-single.mjs [folder] [file]
import { readFileSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

const [folder = "dist", file = `${folder}/leather-sample.html`] = process.argv.slice(2);
const base64 = (name) => gzipSync(readFileSync(`${folder}/${name}`), { level: 9 }).toString("base64");
const page = readFileSync(`${folder}/index.html`, "utf8");
const marker = '<script type="module">';
if (page.split(marker).length !== 2) throw new Error("index.html must have exactly one module script");

const files = `<script id="packed-script" type="text/plain">${base64("leather.js")}</script>
    <script id="packed-wasm" type="text/plain">${base64("leather_bg.wasm")}</script>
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
