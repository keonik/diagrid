// Validates .tldr files with tldraw's own schema: migrate each to the current schema, then put
// every record into a real tldraw store, which checks each one.
//   TLDRAW_NODE_DIR=<dir with node_modules/@tldraw/tlschema and @tldraw/store> \
//     node scripts/validate_tldraw.mjs file.tldr [more.tldr ...]
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const dir = process.env.TLDRAW_NODE_DIR;
if (!dir) {
  console.error('set TLDRAW_NODE_DIR (a directory where `npm i tldraw` was run)');
  process.exit(2);
}
const req = createRequire(path.join(dir, 'package.json'));
const { createTLSchema } = req('@tldraw/tlschema');
const { Store } = req('@tldraw/store');

let bad = 0;
for (const file of process.argv.slice(2)) {
  const doc = JSON.parse(fs.readFileSync(file, 'utf8'));
  const schema = createTLSchema();
  const snapshot = Object.fromEntries(doc.records.map((r) => [r.id, r]));
  const migrated = schema.migrateStoreSnapshot({ schema: doc.schema, store: snapshot });
  if (migrated.type !== 'success') {
    console.log(`${file}: migration failed: ${JSON.stringify(migrated.reason)}`);
    bad++;
    continue;
  }
  const store = new Store({ schema, props: {} });
  try {
    store.put(Object.values(migrated.value));
    const all = store.allRecords();
    // every binding must point at shapes that exist
    const ids = new Set(all.map((r) => r.id));
    const dangling = all.filter((r) => r.typeName === 'binding' && !(ids.has(r.fromId) && ids.has(r.toId)));
    if (dangling.length) throw new Error(`${dangling.length} bindings point at missing shapes`);
    const shapes = all.filter((r) => r.typeName === 'shape').length;
    const bindings = all.filter((r) => r.typeName === 'binding').length;
    console.log(`${file}: ok (${shapes} shapes, ${bindings} bindings)`);
  } catch (e) {
    console.log(`${file}: INVALID: ${String(e.message || e).split('\n').slice(0, 4).join(' | ')}`);
    bad++;
  }
}
process.exit(bad ? 1 : 0);
