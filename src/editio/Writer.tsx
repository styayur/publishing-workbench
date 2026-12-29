import { useEffect, useRef, useState, lazy, Suspense } from 'react';

const Reading = lazy(() => import('./Reading'));
import { api, desktop, message } from '../api';
import {
  civil,
  dateFields,
  delta,
  eventNames,
  project,
  type Catalog,
  type Edition,
  type Header,
} from './model';
import * as store from './store';

interface Props {
  rows: Edition[];
  catalog: Catalog;
  langs: string[];
  close: () => void;
  update: (e: Edition) => void;
  add: (h: Header, lang: string) => void;
  choose: (id: string) => void;
  tools: (row: Edition, page: 'Publish' | 'Extensions' | 'Editor') => void;
}
type Proof = {
  document: string;
  diff: string;
  rendered: string;
  target: string;
  issued: number;
  confirmation: string;
  status?: string;
  error?: { message: string };
};

function Pane({
  row,
  update,
  catalog,
  tools,
  notify,
  lock,
  blocked,
}: {
  row: Edition;
  notify: (id: string, dirty: boolean) => void;
  lock: (id: string, busy: boolean) => void;
  blocked: boolean;
} & Pick<Props, 'catalog' | 'update' | 'tools'>) {
  const [item, set] = useState(row);
  const [saved, setSaved] = useState(row);
  const [state, status] = useState('已保存');
  const [error, fail] = useState('');
  const [preview, toggle] = useState(false);
  const [history, list] = useState<Edition[]>([]);
  const [proof, setProof] = useState<Proof>();
  const [busy, setBusy] = useState(false);
  const [date, setDate] = useState(row.head.publishedDate || civil());
  const [receipt, result] = useState('');
  const [confirmed, confirm] = useState(false);
  const [meta, showMeta] = useState(false);
  const [lookup, filter] = useState('');
  const [review, setReview] = useState(false);
  const session = useRef(crypto.randomUUID());
  const current = useRef(row);
  const stored = useRef(row);
  const timer = useRef<number>(0);
  const queue = useRef(Promise.resolve());
  const editor = useRef<HTMLTextAreaElement>(null);
  const { head: h, content: c } = item;
  const { id } = h;
  const dirty = item !== saved;
  function report(e: unknown) {
    fail(message(e));
  }
  function persist() {
    clearTimeout(timer.current);
    queue.current = queue.current.then(async () => {
      const snapshot = current.current;
      if (snapshot === stored.current) return;
      status('保存中…');
      try {
        const next = await store.save(
          {
            ...snapshot,
            head: { ...snapshot.head, version: stored.current.head.version },
          },
          session.current,
        );
        stored.current = next;
        setSaved(next);
        update(next);
        if (snapshot === current.current) {
          set(next);
          current.current = next;
          status('已保存');
          fail('');
          notify(id, false);
        } else status('未保存');
      } catch (e) {
        status('保存失败');
        report(e);
      }
    });
  }
  function change(
    fields: Partial<Header>,
    patch: Partial<Edition['content']> = {},
  ) {
    const next = {
      head: {
        ...current.current.head,
        ...fields,
        updatedAt: new Date().toISOString(),
      },
      content: { ...current.current.content, ...patch },
    };
    current.current = next;
    set(next);
    status('未保存');
    notify(id, true);
    setProof(undefined);
    confirm(false);
    queue.current = queue.current
      .then(() =>
        current.current === next
          ? store.stage(next, session.current)
          : undefined,
      )
      .catch((e) => {
        status('中断备份失败');
        report(e);
      });
    clearTimeout(timer.current);
    timer.current = window.setTimeout(persist, 500);
  }
  useEffect(() => () => clearTimeout(timer.current), []);
  function image() {
    const src = window.prompt('图片的相对路径，例如 images/page.jpg');
    if (!src) return;
    if (
      src.includes(String.fromCharCode(0)) ||
      /^(?:[a-z]+:|[\\/])|[\n\r()<>]|(?:^|[\\/])\.\.(?:[\\/]|$)/i.test(src)
    ) {
      fail('请使用工作目录内的相对路径');
      return;
    }
    const el = editor.current;
    if (!el) return;
    const body =
      c.body.slice(0, el.selectionStart) +
      '![图片](<' +
      src.replaceAll('\\', '/') +
      '>)' +
      c.body.slice(el.selectionEnd);
    change({}, { body });
  }
  async function build(approve: boolean) {
    lock(id, true);
    setBusy(true);
    fail('');
    result('');
    try {
      if (h.status === 'private')
        throw Error('请先将私有版本改为草稿，再审校出版。');
      if (!c.title.trim() || !c.body.trim() || !c.summary.trim())
        throw Error('请填写标题、正文与摘要');
      if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(h.slug))
        throw Error('Slug 仅支持小写字母、数字和单连字符');
      if (!date || date > civil())
        throw Error('首次出版日期须为今天或历史日期');
      if (
        h.number &&
        [...catalog.rows.values()].some(
          (x) => x.number === h.number && h.workId !== x.workId,
        )
      )
        throw Error('不同作品使用了相同编号');
      const candidate = project({
        ...item,
        head: { ...h, status: 'published', publishedDate: date },
      });
      const response = await api<Proof>('review_edition', {
        content: candidate,
        version: h.version,
        confirmation: approve ? proof?.confirmation : null,
        issued: approve ? proof?.issued : null,
      });
      if (!approve) {
        setProof(response);
        return;
      }
      setProof(undefined);
      if (response.status !== 'success')
        throw Error(response.error?.message || '请在出版历史中核对结果');
      result('已写入本地站点并核对回执。未推送或部署。');
      change({ status: 'published', publishedDate: date });
      persist();
    } catch (e) {
      setProof(undefined);
      report(e);
    } finally {
      confirm(false);
      setBusy(false);
      lock(id, false);
    }
  }
  return (
    <article className="pane">
      <div className="paneBar">
        <span>{h.language || '语言未定'}</span>
        <small role="status">{state}</small>
        <button disabled={busy || !dirty} onClick={persist}>
          保存
        </button>
        <button disabled={preview || busy} onClick={image}>
          图片
        </button>
        <button aria-pressed={preview} onClick={() => toggle(!preview)}>
          {preview ? '源码' : '预览'}
        </button>
        <button onClick={() => store.download([item])}>导出</button>
      </div>
      {error && (
        <div role="alert" className="problem">
          {error}
          {dirty && <> · 请导出本次修改后恢复，原稿已保留。</>}
        </div>
      )}
      <div className="paper">
        <input
          className="heading"
          disabled={busy}
          aria-label="文章标题"
          placeholder="写下标题…"
          value={c.title}
          onChange={(e) =>
            change({ title: e.target.value }, { title: e.target.value })
          }
        />
        <details
          className="meta"
          onToggle={(e) => showMeta(e.currentTarget.open)}
        >
          <summary>
            作品详情 ·{' '}
            {h.status === 'private'
              ? '私有'
              : h.status === 'published'
                ? '已出版'
                : '草稿'}{' '}
            {h.number}
          </summary>
          {meta && (
            <fieldset disabled={busy}>
              <label>
                语言
                <input
                  value={h.language}
                  onChange={(e) => change({ language: e.target.value })}
                />
              </label>
              <label>
                编号
                <input
                  value={h.number}
                  onChange={(e) => change({ number: e.target.value })}
                />
              </label>
              <label>
                合集
                <input
                  value={h.collection}
                  onChange={(e) => change({ collection: e.target.value })}
                />
              </label>
              <label>
                合集顺序
                <input
                  type="number"
                  min="0"
                  value={h.order}
                  onChange={(e) => change({ order: Number(e.target.value) })}
                />
              </label>
              <label>
                Slug
                <input
                  readOnly={!!h.publishedDate && !!saved.head.slug}
                  value={h.slug}
                  onChange={(e) =>
                    change({ slug: e.target.value }, { slug: e.target.value })
                  }
                />
              </label>
              <label>
                状态
                <select
                  disabled={h.status === 'published'}
                  value={h.status}
                  onChange={(e) => {
                    const status = e.target.value as Header['status'];
                    const metadata: Record<string, unknown> = {
                      ...c.metadata,
                      status,
                    };
                    if (status === 'draft') {
                      delete metadata.visibility;
                      delete metadata.private;
                    }
                    change({ status }, { metadata });
                  }}
                >
                  <option value="draft">草稿</option>
                  <option value="private">私有</option>
                  {h.status === 'published' && (
                    <option value="published">已出版</option>
                  )}
                </select>
              </label>
              <label className="wide">
                摘要
                <textarea
                  value={c.summary}
                  onChange={(e) => change({}, { summary: e.target.value })}
                />
              </label>
              {dateFields
                .filter((k) => !['createdAt', 'updatedAt'].includes(k))
                .map((k) => (
                  <label key={k}>
                    {eventNames[k]}
                    <input
                      readOnly={k === 'publishedDate'}
                      type="date"
                      value={h[k]}
                      onChange={(e) => change({ [k]: e.target.value })}
                    />
                  </label>
                ))}
              <label className="wide">
                查找要关联的作品
                <input
                  value={lookup}
                  onChange={(e) => filter(e.target.value)}
                />
              </label>
              <label className="wide">
                关联已有作品
                <select
                  value={h.workId}
                  onChange={(e) => {
                    const parent = catalog.editions(e.target.value)[0];
                    if (
                      parent &&
                      window.confirm('保留当前版本 ID 与正文，确认关联该作品？')
                    )
                      change({
                        workId: parent.workId,
                        number: parent.number,
                        collection: parent.collection,
                        order: parent.order,
                      });
                  }}
                >
                  {[
                    h.workId,
                    ...[...catalog.works.keys()]
                      .filter(
                        (key) =>
                          key !== h.workId &&
                          catalog
                            .editions(key)
                            .some((x) =>
                              x.title
                                .toLowerCase()
                                .includes(lookup.toLowerCase()),
                            ),
                      )
                      .slice(0, 50),
                  ].map((key) => (
                    <option key={key} value={key}>
                      {catalog.editions(key)[0]?.title || key}
                    </option>
                  ))}
                </select>
              </label>
            </fieldset>
          )}
          <small>
            {h.slug && '/writing/' + h.slug + '/ · '}计划不触发自动出版
          </small>
        </details>
        {preview ? (
          <>
            <p>草稿阅读预览 · 未构建站点</p>
            <Suspense fallback="正在预览…">
              <Reading body={c.body} />
            </Suspense>
          </>
        ) : (
          <textarea
            ref={editor}
            disabled={busy}
            className="prose"
            aria-label="正文 Markdown"
            placeholder="从第一段开始…"
            value={c.body}
            onChange={(e) => change({}, { body: e.target.value })}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === 's') {
                e.preventDefault();
                persist();
              }
            }}
          />
        )}
        <details
          onToggle={(e) => {
            if (e.currentTarget.open)
              void store.revisions(id).then(list).catch(report);
          }}
        >
          <summary>
            修订记录 ·{' '}
            {h.updatedAt ? new Date(h.updatedAt).toLocaleString() : '时间未知'}
          </summary>
          <pre>{delta(saved.content.body, c.body)}</pre>
          {history.map((old) => (
            <details key={old.head.version}>
              <summary>
                {old.head.title} · {old.head.updatedAt || '原始版本'}
              </summary>
              <pre>{delta(old.content.body, c.body)}</pre>
              <button
                disabled={busy || dirty}
                onClick={() => {
                  change(
                    { title: old.head.title },
                    {
                      title: old.content.title,
                      summary: old.content.summary,
                      body: old.content.body,
                    },
                  );
                  persist();
                }}
              >
                恢复此版正文与标题，保留当前修订
              </button>
            </details>
          ))}
        </details>
        {desktop && (
          <>
            <div className="paneBar">
              <button
                disabled={blocked || busy || dirty}
                onClick={() => tools(item, 'Extensions')}
              >
                站点设置
              </button>
              <button
                disabled={blocked || busy || dirty}
                onClick={() => tools(item, 'Publish')}
              >
                出版历史与扩展
              </button>
              <button
                disabled={busy || dirty}
                className="primary"
                onClick={() => setReview(!review)}
              >
                出版审校
              </button>
            </div>
            {review && (
              <div className="proof">
                <h2>Unified Site · 本地出版</h2>
                <label>
                  首次出版日期
                  <input
                    type="date"
                    disabled={busy || !!h.publishedDate}
                    value={date}
                    onChange={(e) => {
                      setDate(e.target.value);
                      setProof(undefined);
                      confirm(false);
                    }}
                  />
                </label>
                <button
                  disabled={busy || dirty}
                  onClick={() => void build(false)}
                >
                  {busy ? '正在处理…' : '构建站点预览'}
                </button>
                {proof && (
                  <>
                    <p>{proof.target}</p>
                    <Suspense fallback="正在预览…">
                      <Reading html={proof.rendered} />
                    </Suspense>
                    <h3>写入前差异</h3>
                    <pre>{proof.diff}</pre>
                    <label>
                      <input
                        type="checkbox"
                        checked={confirmed}
                        onChange={(e) => confirm(e.target.checked)}
                      />
                      已核对构建页面和差异，授权写入本地站点
                    </label>
                    <button
                      disabled={busy || dirty || !confirmed}
                      onClick={() => void build(true)}
                    >
                      确认出版
                    </button>
                  </>
                )}
                <p role="status">{receipt}</p>
              </div>
            )}
          </>
        )}
      </div>
    </article>
  );
}

export default function Writer({
  rows,
  catalog,
  langs,
  close,
  update,
  add,
  choose,
  tools,
}: Props) {
  const h = catalog.rows.get(rows[0].head.id) ?? rows[0].head;
  const [dirty, track] = useState(new Set<string>());
  const [active, mark] = useState(new Set<string>());
  const blocked = dirty.size > 0 || active.size > 0;
  function lock(id: string, busy: boolean) {
    mark((prev) => {
      const next = new Set(prev);
      if (busy) next.add(id);
      else next.delete(id);
      return next;
    });
  }
  const [other, setOther] = useState('');
  const [single, collapse] = useState(false);
  const [lang, language] = useState(catalog.missing(h, langs)[0] ?? '');
  const editions = catalog.editions(h.workId);
  useEffect(() => {
    const before = (e: BeforeUnloadEvent) => {
      if (blocked) e.preventDefault();
    };
    window.addEventListener('beforeunload', before);
    return () => window.removeEventListener('beforeunload', before);
  }, [blocked]);
  function notify(id: string, flag: boolean) {
    track((prev) => {
      const s = new Set(prev);
      if (flag) s.add(id);
      else s.delete(id);
      return s;
    });
  }
  const paired = rows.length === 2 && !single;
  return (
    <div className="suseng writing">
      <header className="writerBar">
        <button
          disabled={active.size > 0}
          onClick={() => {
            if (
              !dirty.size ||
              window.confirm(
                '修改尚未保存。离开后请检查中断备份，建议先导出。确定离开？',
              )
            )
              close();
          }}
        >
          ‹ 返回日程
        </button>
        {paired ? (
          <button disabled={blocked} onClick={() => collapse(true)}>
            单栏
          </button>
        ) : (
          <>
            {editions.length > 1 && (
              <select
                aria-label="并排译本"
                disabled={blocked}
                value={other}
                onChange={(e) => {
                  setOther('');
                  if (e.target.value) {
                    collapse(false);
                    choose(e.target.value);
                  }
                }}
              >
                <option value="">并排译本</option>
                {editions
                  .filter((x) => x.id !== h.id)
                  .map((x) => (
                    <option value={x.id} key={x.id}>
                      {x.language} · {x.title}
                    </option>
                  ))}
              </select>
            )}
            <input
              aria-label="新译本语言"
              placeholder="语言"
              value={lang}
              onChange={(e) => language(e.target.value)}
            />
            <button
              disabled={
                blocked ||
                !lang.trim() ||
                editions.some(
                  (x) => x.language.toLowerCase() === lang.trim().toLowerCase(),
                )
              }
              onClick={() => {
                collapse(false);
                add(catalog.rows.get(h.id) ?? h, lang.trim());
                language('');
              }}
            >
              ＋ 译本
            </button>
          </>
        )}
      </header>
      <main className={paired ? 'panes paired' : 'panes'}>
        {rows.slice(0, paired ? 2 : 1).map((row) => (
          <Pane
            key={row.head.id}
            {...{ row, update, catalog, tools, notify, lock, blocked }}
          />
        ))}
      </main>
    </div>
  );
}
