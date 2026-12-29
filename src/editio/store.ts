import { api, desktop } from '../api';
import type { Content } from '../models';
import {
  check,
  legacy,
  portable,
  restricted,
  type Edition,
  type Header,
} from './model';

type Saved = Edition | { legacy: Content };
type Rescue = { session: string; row: Edition };
const normalize = (r: Saved) => ('legacy' in r ? legacy(r.legacy) : check(r));
let opening: Promise<IDBDatabase> | undefined;
function db() {
  return (opening ??= new Promise<IDBDatabase>((resolve, reject) => {
    const req = indexedDB.open('suseng', 1);
    req.onupgradeneeded = () => {
      for (const s of ['heads', 'editions', 'revisions', 'rescue'])
        req.result.createObjectStore(s);
    };
    req.onsuccess = () => {
      req.result.onversionchange = () => req.result.close();
      resolve(req.result);
    };
    req.onerror = () => reject(req.error);
    req.onblocked = () => reject(Error('请关闭其他窗口，再重新载入'));
  }));
}
function native<T>(
  op: string,
  id = '',
  session = '',
  row: Edition | null = null,
) {
  return api<T>('edition', { op, id, session, row });
}
function read<T>(r: IDBRequest<T>) {
  return new Promise<T>((resolve, reject) => {
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}
async function lookup(store: string) {
  return (await db()).transaction(store).objectStore(store);
}
async function write<T>(
  stores: string[],
  run: (
    t: IDBTransaction,
    done: (v: T) => void,
    fail: (e: Error) => void,
  ) => void,
) {
  const tx = (await db()).transaction(stores, 'readwrite', {
    durability: 'strict',
  });
  return new Promise<T>((resolve, reject) => {
    let result: T;
    tx.oncomplete = () => resolve(result);
    tx.onabort = () => reject(tx.error ?? Error('保存中断，修改尚未写入'));
    run(
      tx,
      (v) => (result = v),
      (e) => {
        reject(e);
        tx.abort();
      },
    );
  });
}
export async function index(): Promise<Header[]> {
  if (desktop)
    return (await native<(Header | { legacy: Content })[]>('index')).map((r) =>
      'legacy' in r ? legacy(r.legacy).head : r,
    );
  const conn = await db();
  const tx = conn.transaction(['heads', 'editions']);
  const [list, keys] = await Promise.all([
    read<Header[]>(tx.objectStore('heads').getAll()),
    read(tx.objectStore('editions').getAllKeys()),
  ]);
  if (
    keys.length === list.length &&
    list.every(
      (h, i) =>
        h?.id === keys[i] &&
        typeof h.title === 'string' &&
        h.version > 0 &&
        typeof h.workId === 'string' &&
        typeof h.language === 'string' &&
        typeof h.collection === 'string' &&
        typeof h.slug === 'string' &&
        Number.isSafeInteger(h.order),
    )
  )
    return list;
  return write<Header[]>(['heads', 'editions'], (t, done, fail) => {
    const req = t.objectStore('editions').getAll();
    req.onsuccess = () => {
      try {
        const heads: Header[] = req.result.map((r: Edition) => check(r).head);
        const store = t.objectStore('heads');
        store.clear();
        for (const h of heads) store.put(h, h.id);
        done(heads);
      } catch {
        fail(Error('本地数据损坏，请检查备份'));
      }
    };
  });
}
export async function get(id: string) {
  const r = desktop
    ? await native<Saved>('get', id)
    : await read((await lookup('editions')).get(id));
  if (!r) throw Error('找不到该版本，请重新加载');
  return normalize(r);
}
export async function rescue(): Promise<Rescue[]> {
  return desktop ? native('rescue') : read((await lookup('rescue')).getAll());
}
export async function stage(row: Edition, session: string) {
  if (desktop) return native<void>('stage', row.head.id, session, row);
  return write<void>(['rescue'], (t) =>
    t.objectStore('rescue').put({ row, session }, session),
  );
}
export async function discard(session: string) {
  if (desktop) return native<void>('discard', '', session);
  return write<void>(['rescue'], (t) =>
    t.objectStore('rescue').delete(session),
  );
}
export async function save(
  row: Edition,
  session = crypto.randomUUID() as string,
) {
  check(row);
  const { id, version } = row.head;
  if (desktop) return check(await native<Edition>('save', id, session, row));
  return write<Edition>(
    ['editions', 'heads', 'revisions', 'rescue'],
    (tx, done, fail) => {
      const store = tx.objectStore('editions');
      const req = store.get(id);
      req.onsuccess = () => {
        const old = req.result as Edition | undefined;
        if (
          (old?.head.version ?? 0) !== version ||
          (old?.head.publishedDate &&
            old.head.publishedDate !== row.head.publishedDate)
        ) {
          fail(Error('版本已变化，请保留本次修改为副本，重新打开原作对比'));
          return;
        }
        if (old) tx.objectStore('revisions').add(old, [id, version]);
        const next = { ...row, head: { ...row.head, version: version + 1 } };
        store.put(next, id);
        tx.objectStore('heads').put(next.head, id);
        tx.objectStore('rescue').delete(session);
        done(next);
      };
    },
  );
}
export async function revisions(id: string): Promise<Edition[]> {
  if (desktop) return (await native<Saved[]>('revisions', id)).map(normalize);
  const req = (await lookup('revisions')).openCursor(
    IDBKeyRange.bound([id, 0], [id, Number.MAX_SAFE_INTEGER]),
    'prev',
  );
  return new Promise((resolve, reject) => {
    const items: Edition[] = [];
    req.onerror = () => reject(req.error);
    req.onsuccess = () => {
      if (!req.result || items.length === 20) {
        resolve(items);
        return;
      }
      items.push(check(req.result.value));
      req.result.continue();
    };
  });
}
export async function search(
  text: string,
  signal: AbortSignal,
): Promise<Set<string>> {
  if (desktop) return new Set(await native<string[]>('search', text));
  const hits = new Set<string>();
  let key: string | undefined;
  while (!signal.aborted) {
    const rows: Edition[] = await read(
      (await lookup('editions')).getAll(
        key ? IDBKeyRange.lowerBound(key, true) : null,
        128,
      ),
    );
    for (const r of rows) {
      if (
        (r.content.body + ' ' + r.content.summary)
          .toLowerCase()
          .includes(text.toLowerCase())
      )
        hits.add(r.head.id);
    }
    if (rows.length < 128) break;
    key = rows.at(-1)!.head.id;
  }
  return hits;
}
export function download(rows: Edition[]) {
  const url = URL.createObjectURL(
    new Blob(
      [JSON.stringify({ format: 'suseng/1', editions: rows.map(portable) })],
      { type: 'application/json' },
    ),
  );
  const a = document.createElement('a');
  a.download = 'suseng-' + new Date().toISOString().slice(0, 10) + '.json';
  a.href = url;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 30000);
}
export async function decodeFile(file: File): Promise<Edition[]> {
  if (file.size > 64_000_000) throw Error('导入文件过大');
  const { importContent } = await import('../editor/import');
  const raw = await file.text(),
    json = /\.json$/i.test(file.name);
  const source = json ? JSON.parse(raw) : null;
  if (source?.format === 'suseng/1') {
    if (!Array.isArray(source.editions) || !source.editions.length)
      throw Error('备份为空');
    return source.editions.map((item: Edition) => {
      const content = importContent(JSON.stringify(item.content), true);
      const head = { ...item.head, version: 0 };
      if (restricted(content.metadata)) head.status = 'private';
      return portable(check({ head, content }));
    });
  }
  const c = importContent(raw, json);
  if (/\.mdx$/i.test(file.name)) c.format = 'mdx';
  return [portable(legacy(c))];
}
