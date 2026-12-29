import type { Content } from '../models';

export interface Header {
  id: string;
  workId: string;
  version: number;
  title: string;
  language: string;
  number: string;
  collection: string;
  order: number;
  status: 'draft' | 'private' | 'published';
  createdAt: string;
  updatedAt: string;
  publishedDate: string;
  scheduledDate: string;
  editorialDate: string;
  writingDate: string;
  reviewDate: string;
  translationDate: string;
  slug: string;
}
export interface Edition {
  head: Header;
  content: Content;
}
export const pad = (n: number) => String(n).padStart(2, '0');
export const civil = (d = new Date()) =>
  `${String(d.getFullYear()).padStart(4, '0')}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export function day(s: string) {
  const d = new Date(2000, 0, 1, 12);
  const [y, m, n] = s.split('-').map(Number);
  d.setFullYear(y, m - 1, n);
  return d;
}
export function valid(s: string) {
  return (
    /^\d{4}-\d{2}-\d{2}$/.test(s) && s >= '0001-01-01' && civil(day(s)) === s
  );
}
export function shift(s: string, days: number, months = 0) {
  const d = day(s);
  const n = d.getDate();
  d.setDate(1);
  d.setMonth(d.getMonth() + months + 1, 0);
  d.setDate(Math.min(n, d.getDate()) + days);
  const next = civil(d);
  return valid(next) ? next : s;
}
export const monday = (s: string) => (day(s).getDay() + 6) % 7;
export const eventNames = {
  createdAt: '创建',
  writingDate: '写作',
  reviewDate: '审校',
  scheduledDate: '计划出版',
  publishedDate: '首次出版',
  translationDate: '译本准备',
  updatedAt: '修订',
  editorialDate: '编排',
};
export type DateKey = keyof typeof eventNames;
export const dateFields = Object.keys(eventNames) as DateKey[];
export function eventDay(value: string) {
  if (!value || valid(value)) return value;
  const d = new Date(value);
  return Number.isFinite(d.valueOf()) ? civil(d) : '';
}
export function events(h: Header) {
  const days = new Map<string, string[]>();
  for (const key of dateFields) {
    const date = eventDay(h[key]);
    if (!date || (key === 'updatedAt' && h.updatedAt === h.createdAt)) continue;
    days.set(date, [...(days.get(date) ?? []), eventNames[key]]);
  }
  return days;
}
export class Catalog {
  rows = new Map<string, Header>();
  dates = new Map<string, Set<string>>();
  works = new Map<string, Set<string>>();
  constructor(rows: Header[] = []) {
    rows.forEach((h) => this.put(h));
  }
  put(h: Header) {
    const prev = this.rows.get(h.id);
    if (prev) {
      this.works.get(prev.workId)?.delete(h.id);
      if (!this.works.get(prev.workId)?.size) this.works.delete(prev.workId);
      for (const d of events(prev).keys()) {
        const ids = this.dates.get(d);
        ids?.delete(h.id);
        if (!ids?.size) this.dates.delete(d);
      }
    }
    this.rows.set(h.id, h);
    const add = (map: Map<string, Set<string>>, key: string) => {
      if (!map.has(key)) map.set(key, new Set());
      map.get(key)!.add(h.id);
    };
    add(this.works, h.workId);
    for (const d of events(h).keys()) add(this.dates, d);
  }
  editions(id: string) {
    return Array.from(this.works.get(id) ?? [], (key) => this.rows.get(key)!);
  }
  missing(h: Header, langs: string[]) {
    const present = this.editions(h.workId).map((x) =>
      x.language.toLowerCase(),
    );
    return langs.filter((l) => !present.includes(l.toLowerCase()));
  }
}
export function restricted(m: Content['metadata']) {
  return (
    m.status === 'private' || m.visibility === 'private' || m.private === true
  );
}
export function legacy(content: Content): Edition {
  const m = content.metadata;
  const text = (key: string) =>
    typeof m[key] === 'string' ? String(m[key]) : '';
  const date = (key: string) => (valid(text(key)) ? text(key) : '');
  const id = content.article_id;
  const status = restricted(m)
    ? 'private'
    : m.status === 'published'
      ? 'published'
      : 'draft';
  return {
    content,
    head: {
      id,
      workId: id,
      version: 0,
      title: content.title,
      slug: content.slug,
      number: text('identifier'),
      collection: text('collection'),
      order: Number(m.editorialOrder) || 0,
      language: text('language'),
      status,
      createdAt: date('createdAt'),
      updatedAt: date('updatedAt'),
      publishedDate:
        date('publishedDate') || (status === 'published' ? date('date') : ''),
      scheduledDate: date('scheduledDate'),
      editorialDate: date('editorialDate'),
      writingDate: '',
      reviewDate: '',
      translationDate: '',
    },
  };
}
export function create(
  date: string,
  language: string,
  parent?: Header,
): Edition {
  const id = crypto.randomUUID();
  const now = new Date().toISOString();
  const row = legacy({
    article_id: id,
    format: 'markdown',
    source_path: null,
    title: '',
    slug: '',
    summary: '',
    body: '',
    authors: [],
    tags: [],
    cover: null,
    metadata: {},
  });
  return {
    ...row,
    head: {
      ...row.head,
      workId: parent?.workId ?? id,
      number: parent?.number ?? '',
      collection: parent?.collection ?? '',
      order: parent?.order ?? 0,
      language,
      createdAt: now,
      updatedAt: now,
      writingDate: parent ? '' : date,
      translationDate: parent ? date : '',
    },
  };
}
export function check(row: Edition) {
  const h = row.head;
  if (
    h.id !== row.content.article_id ||
    h.title !== row.content.title ||
    h.slug !== row.content.slug ||
    !uuid(h.id) ||
    !uuid(h.workId) ||
    !Number.isSafeInteger(h.version) ||
    h.version < 0 ||
    !Number.isSafeInteger(h.order) ||
    h.order < 0 ||
    !['draft', 'published', 'private'].includes(h.status) ||
    [h.number, h.language, h.collection, h.title, h.slug].some(
      (s) => typeof s !== 'string',
    ) ||
    dateFields.some(
      (k) =>
        typeof h[k] !== 'string' ||
        (h[k] &&
          !valid(h[k]) &&
          !(
            ['createdAt', 'updatedAt'].includes(k) &&
            /^\d{4}-\d{2}-\d{2}T/.test(h[k]) &&
            eventDay(h[k])
          )),
    )
  )
    throw Error('版本数据异常，请从备份恢复');
  return row;
}
const uuid = (s: string) =>
  /^[a-f\d]{8}-(?:[a-f\d]{4}-){3}[a-f\d]{12}$/i.test(s);
export function project({ content, head: h }: Edition) {
  const metadata = { ...content.metadata };
  for (const [k, v] of Object.entries({
    identifier: h.number,
    language: h.language,
    collection: h.collection,
    editorialOrder: h.order,
    editorialDate: h.editorialDate,
    date: h.publishedDate,
    status: h.status,
  })) {
    if (v !== '' && v !== 0) metadata[k] = v;
    else delete metadata[k];
  }
  return { ...content, metadata };
}
export function portable(row: Edition) {
  const content = {
    ...row.content,
    source_path: null,
    metadata: { ...row.content.metadata },
  };
  for (const k of Object.keys(content.metadata))
    if (
      k.startsWith('_') ||
      /^(authorization|token|password|api[_-]?key|app[_-]?password|github[_-]?token)$/i.test(
        k,
      )
    )
      delete content.metadata[k];
  return { head: row.head, content };
}
export function delta(prev: string, next: string) {
  const a = prev.split('\n'),
    b = next.split('\n');
  let i = 0;
  while (i < a.length && i < b.length && a[i] === b[i]) i++;
  while (a.length > i && b.length > i && a.at(-1) === b.at(-1)) {
    a.pop();
    b.pop();
  }
  return (
    [
      ...a.slice(i).map((s) => '- ' + s),
      ...b.slice(i).map((s) => '+ ' + s),
    ].join('\n') || '正文相同'
  );
}
export function comparable(row: Edition) {
  const item = portable(row);
  return JSON.stringify(
    { ...item, head: { ...item.head, version: 0 } },
    (_, v) =>
      v && typeof v === 'object' && !Array.isArray(v)
        ? Object.fromEntries(
            Object.entries(v).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)),
          )
        : v,
  );
}
// A repeated transfer of a divergent snapshot refers to the same copy, even
// after an application restart. Never use this ID to replace an existing row.
export async function importCopy(row: Edition): Promise<Edition> {
  const bytes = new TextEncoder().encode('suseng/1/import/' + comparable(row));
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  hash[6] = (hash[6] & 15) | 128;
  hash[8] = (hash[8] & 63) | 128;
  const hex = Array.from(hash.slice(0, 16), (b) =>
    b.toString(16).padStart(2, '0'),
  ).join('');
  const id = [
    hex.slice(0, 8),
    hex.slice(8, 12),
    hex.slice(12, 16),
    hex.slice(16, 20),
    hex.slice(20),
  ].join('-');
  const title = row.head.title + ' · 导入副本';
  return {
    head: {
      ...row.head,
      version: 0,
      id,
      workId: id,
      title,
      status: row.head.status === 'private' ? 'private' : 'draft',
      publishedDate: '',
      slug: '',
    },
    content: { ...row.content, article_id: id, title, slug: '' },
  };
}
