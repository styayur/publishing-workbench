import { strict as assert } from 'node:assert';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'yaml';
const [flag, source] = process.argv.slice(2);
assert.equal(flag, '--source');
const root = join(source, 'content', 'published');
const seen = new Set();
for (const file of readdirSync(root, { recursive: true })) {
  if (!/\.mdx?$/.test(file)) continue;
  const text = readFileSync(join(root, file), 'utf8');
  const [, fm, body] = text.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n([\s\S]*)$/);
  const h = parse(fm);
  assert.equal(h.status, 'published');
  assert(h.title && h.slug && body.trim());
  assert(!seen.has(h.slug));
  seen.add(h.slug);
  if (file.endsWith('.mdx')) {
    assert.equal(new Date(h.date).toISOString().slice(0, 10), h.date);
    assert(text.includes('# workbench article:'));
    assert(body.includes('Updated integration sample.'));
  }
}
for (const s of [
  'about',
  'now',
  'workbench-e2e-writing',
  'workbench-e2e-project',
  'workbench-e2e-concept',
  'workbench-e2e-library',
])
  assert(seen.has(s));
