import fs from 'node:fs'; import { execFileSync } from 'node:child_process'; import { createRequire } from 'node:module';
const req = createRequire(process.env.MERMAID_NODE_DIR + '/package.json');
const { Resvg } = await import(req.resolve('@resvg/resvg-js'));
const [, , input, out, ...themes] = process.argv;
const font = { fontFiles: ['assets/Arimo.ttf'], loadSystemFonts: false, defaultFontFamily: 'Arimo' };
const pngs = themes.map(t => { execFileSync('target/release/examples/treeview_render', [input, out + '.' + t + '.svg', '--theme', t], { stdio: 'ignore' });
  const r = new Resvg(fs.readFileSync(out + '.' + t + '.svg', 'utf8'), { font }).render(); return { t, w: r.width, h: r.height, png: r.asPng(), pix: r.pixels }; });
// compose side by side as svg of embedded pngs
const W = Math.max(...pngs.map(p => p.w)), H = Math.max(...pngs.map(p => p.h)); const cols = 4; const rows = Math.ceil(pngs.length / cols);
let s = `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="${cols * (W + 10)}" height="${rows * (H + 10)}"><rect width="100%" height="100%" fill="#888"/>`;
pngs.forEach((p, i) => { s += `<image x="${(i % cols) * (W + 10)}" y="${Math.floor(i / cols) * (H + 10)}" width="${p.w}" height="${p.h}" href="data:image/png;base64,${Buffer.from(p.png).toString('base64')}"/>`; });
s += '</svg>';
fs.writeFileSync(out + '.sheet.png', new Resvg(s).render().asPng());
