// A disposable engine for the public Writing contract. No network, MDX or HTML execution.
import {
  readFileSync,
  writeFileSync,
  readdirSync,
  mkdirSync,
  lstatSync,
  existsSync,
} from 'node:fs';
import { join, resolve, sep } from 'node:path';
import { strict as assert } from 'node:assert';
import { parse } from 'yaml';
import { marked } from 'marked';

const read = (p) => readFileSync(p, 'utf8');
const c = JSON.parse(read('contract.json'));
const manifest = JSON.parse(read('site.manifest.json'));
const [source, input, output, to] = process.argv.slice(2);
assert.equal(c.version, 1);
assert.equal(manifest.schemaVersion, 1);
assert.equal(manifest.contentRoot, c.contentRoot);
assert.equal(c.builder.entry, 'scripts/build-static.mjs');
assert.deepEqual([source, output], c.builder.arguments);
assert.deepEqual(c.builder.checks, [
  'Static build:',
  'Internal link check passed:',
  'Artifact audit passed:',
]);
const safe = (s) =>
  typeof s === 'string' && /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(s);
assert.equal(c.slug, 'lower-kebab');
assert(
  safe(c.contentRoot) && c.extensions.length === 1 && c.extensions[0] === 'md',
);
for (const k of ['drafts', 'private', 'published'])
  assert(safe(c.directories[k]) && manifest[k] === c.directories[k]);
assert.equal(new Set(Object.values(c.directories)).size, 3);
assert(safe(c.assets.directory) && c.assets.publicPath === '/garden-assets/');
assert.deepEqual(c.routes, {
  article: '/writing/{slug}/',
  feed: '/rss.xml',
  preview: 'index.html',
});
assert(resolve(to).startsWith(resolve('.build') + sep) && !existsSync(to));
const root = join(input, c.directories.published, 'posts');
const escape = (s) =>
  s
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
const pages = new Map(),
  posts = [],
  pairs = new Set();
const route = (slug) => c.routes.article.replace('{slug}', slug);
const add = (path, body) => {
  assert(!pages.has(path));
  pages.set(path, body);
};
for (const entry of readdirSync(root)) {
  const path = join(root, entry);
  assert(lstatSync(path).isFile() && !lstatSync(path).isSymbolicLink());
  const match = read(path).match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n([\s\S]*)$/);
  assert(match);
  const h = parse(match[1]);
  for (const key of c.frontMatter.required) assert(Object.hasOwn(h, key));
  assert(h.status === 'published' && safe(h.slug) && entry === h.slug + '.md');
  assert(h.visibility === undefined || h.visibility === 'public');
  assert(h.private === undefined || h.private === false);
  assert(h.draft === undefined || h.draft === false);
  assert(
    typeof h.title === 'string' &&
      h.title.trim() &&
      typeof h.description === 'string' &&
      h.description.trim() &&
      Array.isArray(h.tags),
  );
  assert(
    /^\d{4}-\d\d-\d\d$/.test(h.date) &&
      new Date(h.date).toISOString().slice(0, 10) === h.date,
  );
  if (h.identifier || h.language) {
    assert(
      c.languages.includes(h.language) &&
        c.numberPrefixes.some((prefix) => h.identifier?.startsWith(prefix)),
    );
    const key = JSON.stringify([h.identifier, h.language]);
    assert(!pairs.has(key));
    pairs.add(key);
  }
  if (h.collection)
    assert(
      Object.hasOwn(c.collections, h.collection) &&
        safe(c.collections[h.collection]),
    );
  const body = match[2];
  assert(!/[<{]/.test(body) && !/^(\s*)(export|import)\b/m.test(body));
  const html = marked.parse(body);
  assert(!/<(?:img|script|iframe|style|form)\b/i.test(html));
  add(
    route(h.slug),
    '<article><h1>' + escape(h.title) + '</h1>' + html + '</article>',
  );
  posts.push(h);
}
posts.sort(
  (a, b) => b.date.localeCompare(a.date) || a.slug.localeCompare(b.slug),
);
const links = (rows) =>
  rows
    .map((p) => '<a href="' + route(p.slug) + '">' + escape(p.title) + '</a>')
    .join('\n');
let index = links(posts);
for (const [title, id] of Object.entries(c.collections)) {
  assert(safe(id));
  const path = '/collections/' + id + '/';
  const items = posts
    .filter((p) => p.collection === title)
    .sort((a, b) => a.editorialOrder - b.editorialOrder);
  add(path, links(items));
  index += '<a href="' + path + '">' + escape(title) + '</a>';
}
add('/', index + '<a href="' + c.routes.feed + '">RSS</a>');
add(
  c.routes.feed,
  '<?xml version="1.0"?><rss version="2.0"><channel><title>Harbour</title><link>https://example.invalid/</link><description>Synthetic</description>' +
    posts
      .map(
        (p) =>
          '<item><title>' +
          escape(p.title) +
          '</title><link>https://example.invalid' +
          route(p.slug) +
          '</link><pubDate>' +
          new Date(p.date).toUTCString() +
          '</pubDate></item>',
      )
      .join('') +
    '</channel></rss>',
);
console.log('Static build:', posts.length);
for (const page of pages.values())
  for (const [, dest] of page.matchAll(/href="([^"]*)"/g))
    assert(pages.has(dest), 'unresolved or unsafe link');
console.log('Internal link check passed:', pages.size);
for (const [route, html] of pages) {
  const file = route.endsWith('/') ? route + c.routes.preview : route;
  const target = join(to, file);
  assert(resolve(target).startsWith(resolve(to) + sep));
  mkdirSync(join(target, '..'), { recursive: true });
  writeFileSync(target, html, { flag: 'wx' });
  assert(
    !/PRIVATE_CANARY|DRAFT_CANARY|\/private\/|\/drafts\/|authorization:|github_pat_/i.test(
      read(target),
    ),
  );
}
console.log('Artifact audit passed:', pages.size);
