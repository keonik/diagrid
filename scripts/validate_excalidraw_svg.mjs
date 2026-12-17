// Loads .excalidraw.svg files with Excalidraw's own importer (`loadFromBlob`, which reads the
// embedded scene as `decodeSvgBase64Payload` does) and fails if one is rejected. Run with bun:
//   mkdir /tmp/x && cd /tmp/x && npm i @excalidraw/excalidraw react react-dom @happy-dom/global-registrator
//   EXCALIDRAW_DIR=/tmp/x bun scripts/validate_excalidraw_svg.mjs a.excalidraw.svg [more ...]
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const dir = process.env.EXCALIDRAW_DIR;
if (!dir) {
  console.error('set EXCALIDRAW_DIR (a directory where @excalidraw/excalidraw and @happy-dom/global-registrator are installed)');
  process.exit(2);
}
const load = (m) => import(pathToFileURL(path.join(dir, 'node_modules', m)).href);
const { GlobalRegistrator } = await import(pathToFileURL(require.resolve('@happy-dom/global-registrator', { paths: [dir] })).href);
GlobalRegistrator.register();
// Excalidraw's loader checks `"text" in Blob` on the constructor; happy-dom only has it on instances
globalThis.Blob.text = true;
HTMLCanvasElement.prototype.getContext = () => new Proxy({}, { get: (_, k) => (k === 'measureText' ? () => ({ width: 0 }) : () => {}) });
const { loadFromBlob } = await import(pathToFileURL(require.resolve('@excalidraw/excalidraw', { paths: [dir] })).href);

let bad = 0;
for (const file of process.argv.slice(2)) {
  const svg = fs.readFileSync(file, 'utf8');
  try {
    const out = await loadFromBlob(new Blob([svg], { type: 'image/svg+xml' }), null, null);
    console.log(`${file}: ok, ${out.elements.length} elements (${[...new Set(out.elements.map((e) => e.type))].join(', ')})`);
  } catch (e) {
    bad++;
    console.log(`${file}: REJECTED ${e.name}: ${e.message}`);
  }
}
process.exit(bad ? 1 : 0);
