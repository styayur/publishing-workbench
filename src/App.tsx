import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import { desktop, message } from './api';
import {
  Catalog,
  comparable,
  civil,
  create,
  day,
  events,
  portable,
  type Edition,
  type Header,
} from './editio/model';
import * as store from './editio/store';
import { Calendar } from './editio/Calendar';
import './editio/style.css';

type WritingPane = typeof import('./editio/Writer').default;
const Studio = lazy(() => import('./Studio'));
const names = { Schedule: '日程', Works: '作品', Search: '搜索' };
type View = keyof typeof names;
type Tool = {
  page: 'Extensions' | 'Agent' | 'Publish' | 'Editor';
  row?: Edition;
};

function Register({
  rows,
  catalog,
  langs,
  date,
  open,
}: {
  rows: Header[];
  catalog: Catalog;
  langs: string[];
  date?: string;
  open: (id: string) => void;
}) {
  const [offset, set] = useState(0);
  const start = Math.max(
    0,
    Math.min(rows.length - 1, Math.floor(offset / 80) - 4),
  );
  return (
    <div
      className="register"
      onScroll={(e) => set(e.currentTarget.scrollTop)}
      role="list"
      aria-label="作品列表"
    >
      <div style={{ height: rows.length * 80, paddingTop: start * 80 }}>
        {rows.slice(start, start + 32).map((h, i) => {
          const missing = catalog.missing(h, langs);
          return (
            <div
              role="listitem"
              key={h.id}
              aria-setsize={rows.length}
              aria-posinset={start + i + 1}
            >
              <button className="entry" onClick={() => open(h.id)}>
                <span className="lang">{h.language || '—'}</span>
                <span>
                  <strong>{h.title || '未命名作品'}</strong>
                  <small>
                    {[
                      h.number,
                      h.collection,
                      h.status === 'private'
                        ? '私有'
                        : h.status === 'published'
                          ? '已出版'
                          : '草稿',
                      missing.length ? '缺 ' + missing.join(' / ') : '',
                    ]
                      .filter(Boolean)
                      .join(' · ')}
                  </small>
                </span>
                <span className="event">
                  {date
                    ? events(h).get(date)?.join(' · ')
                    : h.publishedDate || h.scheduledDate || ''}
                </span>
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}

function pref(key: string, fallback: string) {
  try {
    return localStorage.getItem('suseng.' + key) ?? fallback;
  } catch {
    return fallback;
  }
}
export default function App() {
  const [catalog, setCatalog] = useState(() => new Catalog());
  const [ready, setReady] = useState(false);
  const [session, setSession] = useState(0);
  const [date, select] = useState(civil);
  const [view, setView] = useState<View>('Schedule');
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState(new Set<string>());
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState('');
  const [Writer, loadWriter] = useState<WritingPane>();
  const [open, setOpen] = useState<Edition[]>([]);
  const [tool, setTool] = useState<Tool>();
  const [recoveries, setRecoveries] = useState<
    Awaited<ReturnType<typeof store.rescue>>
  >([]);
  const [theme, setTheme] = useState(() => pref('theme', 'light'));
  const [languages, setLanguages] = useState(() => pref('languages', 'zh, en'));
  const [collection, setCollection] = useState('');
  const locale = navigator.language.startsWith('zh') ? 'zh-CN' : 'en-GB';
  const menu = useRef<HTMLDetailsElement>(null);
  const searchBox = useRef<HTMLInputElement>(null);
  const file = useRef<HTMLInputElement>(null);
  const langs = [...new Set(languages.split(/[,，\s]+/).filter(Boolean))];
  const fail = useCallback((e: unknown) => setError(message(e)), []);
  const reload = useCallback(async () => {
    const [list, pending] = await Promise.all([store.index(), store.rescue()]);
    setCatalog(new Catalog(list));
    setRecoveries(pending);
    setReady(true);
  }, []);
  useEffect(() => {
    void reload().catch(fail);
  }, [reload, fail]);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem('suseng.theme', theme);
      localStorage.setItem('suseng.languages', languages);
    } catch {
      setError('浏览器未允许保存偏好设置');
    }
  }, [theme, languages]);
  const term = query.trim().toLowerCase();
  useEffect(() => {
    const control = new AbortController();
    setHits(new Set());
    if (!term || view !== 'Search') {
      setSearching(false);
      return;
    }
    setSearching(true);
    const timer = setTimeout(
      () =>
        void store
          .search(term, control.signal)
          .then((s) => {
            if (!control.signal.aborted) {
              setHits(s);
              setSearching(false);
            }
          })
          .catch((e) => {
            if (!control.signal.aborted) {
              setSearching(false);
              fail(e);
            }
          }),
      180,
    );
    return () => {
      clearTimeout(timer);
      control.abort();
    };
  }, [term, view, session, fail]);
  function navigate(v: View) {
    setView(v);
    setCollection('');
    setQuery('');
    setError('');
    if (menu.current) menu.current.open = false;
    if (v === 'Search') requestAnimationFrame(() => searchBox.current?.focus());
  }
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (e.key === 'Escape' && menu.current) menu.current.open = false;
      if (
        (e.ctrlKey || e.metaKey) &&
        e.key.toLowerCase() === 'k' &&
        !open.length &&
        !tool
      ) {
        e.preventDefault();
        navigate('Search');
      }
    }
    document.addEventListener('keydown', key);
    return () => document.removeEventListener('keydown', key);
  }, [open.length, tool]);
  function updated(row: Edition) {
    catalog.put(row.head);
    setSession((n) => n + 1);
  }
  async function begin(id: string, beside = false) {
    const [row, mod] = await Promise.all([
      store.get(id),
      import('./editio/Writer'),
    ]);
    loadWriter(() => mod.default);
    setOpen((prev) => (beside ? [prev[0], row] : [row]));
  }
  async function add(parent?: Header, language = langs[0] ?? '') {
    const [row, mod] = await Promise.all([
      store.save(create(date, language, parent)),
      import('./editio/Writer'),
    ]);
    loadWriter(() => mod.default);
    updated(row);
    setOpen((old) => (parent ? [old[0], row] : [row]));
  }
  async function backup() {
    const rows = [];
    for (const id of catalog.rows.keys()) rows.push(await store.get(id));
    store.download(rows);
  }
  async function ingest(items: Edition[]) {
    let conflicts = 0;
    for (const item of items) {
      if (catalog.rows.has(item.head.id)) {
        const prev = portable(await store.get(item.head.id));
        if (comparable(prev) === comparable(item)) continue;
        const id = crypto.randomUUID();
        item.head = {
          ...item.head,
          id,
          workId: id,
          title: item.head.title + ' · 导入副本',
          status: 'draft',
          publishedDate: '',
          slug: '',
        };
        item.content = {
          ...item.content,
          article_id: id,
          title: item.head.title,
          slug: '',
        };
        conflicts++;
      }
      updated(await store.save(item));
    }
    navigate('Works');
    if (conflicts) setError('同一版本有不同内容，已另存为草稿副本。');
  }
  async function recover(s: (typeof recoveries)[number]) {
    const row = portable(s.row);
    const id = crypto.randomUUID();
    row.head = {
      ...row.head,
      id,
      workId: id,
      version: 0,
      title: row.head.title + ' · 恢复副本',
      status: 'draft',
      publishedDate: '',
      slug: '',
    };
    row.content = {
      ...row.content,
      article_id: id,
      title: row.head.title,
      slug: '',
    };
    await ingest([row]);
    await store.discard(s.session);
    await reload();
  }
  const back = () => {
    navigate('Schedule');
    setOpen([]);
    setTool(undefined);
    void reload().catch(fail);
  };
  const schedule = view === 'Schedule';
  const all = schedule ? [] : [...catalog.rows.values()];
  const rows = schedule
    ? Array.from(catalog.dates.get(date) ?? [], (id) => catalog.rows.get(id)!)
    : all
        .filter(
          (h) =>
            (!collection || h.collection === collection) &&
            (!term ||
              hits.has(h.id) ||
              [h.title, h.slug, h.language, h.number, h.collection]
                .join(' ')
                .toLowerCase()
                .includes(term)),
        )
        .sort(
          (a, b) =>
            a.collection.localeCompare(b.collection) ||
            a.order - b.order ||
            a.workId.localeCompare(b.workId) ||
            a.language.localeCompare(b.language),
        );
  const banner = error && (
    <div role="alert" className="problem">
      {error}
      <button aria-label="关闭错误" onClick={() => setError('')}>
        ×
      </button>
    </div>
  );
  const loading = <p role="status">正在读取本地作品…</p>;
  if (tool)
    return (
      <Suspense fallback={loading}>
        <Studio initial={tool.page} edition={tool.row} close={back} />
      </Suspense>
    );
  if (open.length && Writer)
    return (
      <Suspense fallback={loading}>
        {banner}
        <Writer
          rows={open}
          catalog={catalog}
          langs={langs}
          close={back}
          update={updated}
          add={(h, l) => void add(h, l).catch(fail)}
          choose={(id) => void begin(id, true).catch(fail)}
          tools={(row, page) => setTool({ page, row })}
        />
      </Suspense>
    );
  return (
    <div className="suseng" data-ready={ready}>
      <header className="mast">
        <div className="wordmark">
          <img src="./mark.svg" alt="" width="28" height="28" />
          <strong>Suseng</strong>
        </div>
        <nav aria-label="主导航">
          {(Object.keys(names) as View[]).map((v) => (
            <button
              key={v}
              title={v === 'Search' ? 'Search · Ctrl+K' : v}
              aria-current={v === view ? 'page' : undefined}
              onClick={() => navigate(v)}
            >
              {names[v]}
            </button>
          ))}
        </nav>
        <details ref={menu} className="commands">
          <summary aria-label="菜单">•••</summary>
          <div>
            <button onClick={() => file.current?.click()}>
              导入 Markdown / JSON
            </button>
            <button
              disabled={!catalog.rows.size}
              onClick={() => void backup().catch(fail)}
            >
              备份全部作品
            </button>
            {desktop && (
              <>
                {(['Extensions', 'Agent', 'Editor'] as const).map((page) => (
                  <button key={page} onClick={() => setTool({ page })}>
                    {page} ·{' '}
                    {page === 'Extensions'
                      ? '站点与扩展'
                      : page === 'Agent'
                        ? '提案审校'
                        : '高级编辑与导入'}
                  </button>
                ))}
              </>
            )}
            <label>
              目标语言
              <input
                value={languages}
                onChange={(e) => setLanguages(e.target.value)}
              />
            </label>
            <label>
              外观
              <select value={theme} onChange={(e) => setTheme(e.target.value)}>
                <option value="light">浅色</option>
                <option value="system">跟随系统</option>
                <option value="dark">深色</option>
              </select>
            </label>
            <small>Suseng 0.5.0 · Editio</small>
          </div>
        </details>
        <input
          ref={file}
          hidden
          type="file"
          accept=".md,.mdx,.markdown,.json"
          onChange={(e) => {
            const f = e.target.files?.[0];
            e.target.value = '';
            if (f) void store.decodeFile(f).then(ingest).catch(fail);
          }}
        />
      </header>
      {banner}
      {recoveries.map((s) => (
        <div key={s.session} className="problem">
          上次编辑中断 · {s.row.head.title}
          <button onClick={() => void recover(s).catch(fail)}>
            恢复为副本
          </button>
          <button onClick={() => store.download([s.row])}>导出修改</button>
        </div>
      ))}
      {!ready ? (
        loading
      ) : (
        <main className={schedule ? 'browse' : 'browse full'}>
          {schedule && (
            <Calendar
              date={date}
              catalog={catalog}
              select={select}
              locale={locale}
            />
          )}
          <section className="agenda">
            <div className="agendaTitle">
              <div>
                <small>
                  {schedule
                    ? day(date).toLocaleDateString(locale, { weekday: 'long' })
                    : names[view]}
                </small>
                <h1>
                  {schedule
                    ? day(date).toLocaleDateString(locale, {
                        month: 'long',
                        day: 'numeric',
                      })
                    : view === 'Works'
                      ? '全部作品'
                      : '搜索作品'}
                </h1>
              </div>
              <button
                data-testid="new"
                className="primary"
                onClick={() => void add().catch(fail)}
              >
                ＋ 新作品
              </button>
            </div>
            {view === 'Search' && (
              <input
                ref={searchBox}
                type="search"
                aria-label="搜索作品"
                placeholder="搜索标题、正文、编号或语言"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            )}
            {view === 'Works' && (
              <select
                aria-label="合集"
                value={collection}
                onChange={(e) => setCollection(e.target.value)}
              >
                <option value="">全部合集</option>
                {[...new Set(all.map((h) => h.collection).filter(Boolean))].map(
                  (c) => (
                    <option key={c}>{c}</option>
                  ),
                )}
              </select>
            )}
            <div className="roster">
              <span>{schedule ? '当日日程' : '作品与译本'}</span>
              <small>
                {searching ? '正在检索正文…' : rows.length + ' 个版本'}
              </small>
            </div>
            {rows.length ? (
              <Register
                key={date + view + collection + term}
                rows={rows}
                catalog={catalog}
                langs={langs}
                date={schedule ? date : undefined}
                open={(id) => void begin(id).catch(fail)}
              />
            ) : (
              <div className="empty">
                {schedule ? (
                  <>
                    <strong>这一天还没有安排</strong>
                    <p>新建作品，或在作品详情中安排写作、审校和出版。</p>
                    <button onClick={() => navigate('Works')}>
                      浏览作品 →
                    </button>
                  </>
                ) : searching ? (
                  '正在搜索…'
                ) : term ? (
                  '没有匹配的作品'
                ) : (
                  '从第一篇作品开始，或从菜单导入本地文件。'
                )}
              </div>
            )}
          </section>
        </main>
      )}
      <footer>
        {desktop
          ? '本机工作区 · 计划日期不会自动出版'
          : '仅存于此浏览器。清除网站数据会丢失草稿，请定期导出备份。'}
      </footer>
    </div>
  );
}
