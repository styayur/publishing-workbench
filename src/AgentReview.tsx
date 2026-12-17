import { useState } from 'react';
import type { Content } from './models';
import { draftCopy } from './editor/handoff';
import { Preview } from './preview/Preview';
import { api, message } from './api';

type Publication = {
  target: string;
  document?: string;
  artifact?: string;
  rendered?: string;
  confirmation?: string;
  issued?: number;
  status?: string;
  error?: { message: string };
  receipt?: unknown;
};
type Choice = {
  article_id: string;
  source_id: string;
  path: string;
  missing?: boolean;
};
type Asset = Choice & {
  asset_id: string;
  version: string;
  title: string;
  visibility: string;
  tags: string[];
  media: string[];
  references: string[];
};
type Context = {
  asset: Asset;
  untrusted_content: string;
  backlinks: string[];
  outgoing: string[];
  representations: string[];
  checkpoints: Job[];
};
function editorial<T>(action: string, input: Record<string, string>) {
  return api<T>('editorial', { action, input });
}
type Job = { path: string; plan_id: string; state: string };
type Review = Job & {
  plan: { source_id: string; path: string; diff: string; version: string };
};
function request<T>(action: string, planId?: string) {
  return api<T>('agent_review', { action, planId });
}
export function AgentReview({ content }: { content: Content }) {
  const [sources, setSources] = useState<string[]>([]);
  const [source, setSource] = useState('');
  async function handoff() {
    if (!source || dirty) return;
    try {
      const now = new Date();
      const date = new Date(now.getTime() - now.getTimezoneOffset() * 60000)
        .toISOString()
        .slice(0, 10);
      const copy = draftCopy(content, date);
      if (
        !window.confirm(
          '将标题、摘要、日期、标签和正文复制到 ' +
            source +
            '/' +
            copy.path +
            ' 的新提案？该来源的 Agent 可读取提案。编辑器原稿保持独立。',
        )
      )
        return;
      await propose({ source_id: source, ...copy }, copy.body);
    } catch (e) {
      setError(message(e));
    }
  }
  const [publication, setPublication] = useState<Publication>();
  const [busy, setBusy] = useState(false);
  async function publish(planId: string, preview?: Publication) {
    setBusy(true);
    if (!preview) setPublication(undefined);
    setError('');
    try {
      setPublication(
        await api<Publication>('garden_publication', {
          planId,
          confirmation: preview?.confirmation ?? null,
          issued: preview?.issued ?? null,
        }),
      );
    } catch (e) {
      setError(message(e));
      setPublication(undefined);
    } finally {
      setBusy(false);
    }
  }
  const [jobs, setJobs] = useState<Job[]>([]);
  const [review, setReview] = useState<Review>();
  const [error, setError] = useState('');
  const [assets, setAssets] = useState<Asset[]>([]);
  const [query, setQuery] = useState('');
  const [matches, setMatches] = useState<Asset[]>();
  const [context, setContext] = useState<Context>();
  const [body, setBody] = useState('');
  const dirty = context && body !== context.untrusted_content;
  function discard() {
    return !dirty || window.confirm('离开会丢失未提交的修订，继续吗？');
  }
  async function search() {
    setBusy(true);
    setError('');
    try {
      setMatches(
        query.trim()
          ? await editorial<Asset[]>('search_assets', { query: query.trim() })
          : undefined,
      );
    } catch (e) {
      setMatches([]);
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }
  async function openAsset(asset_id: string) {
    if (!discard()) return;
    setBusy(true);
    setError('');
    setPublication(undefined);
    setReview(undefined);
    setContext(undefined);
    setBody('');
    try {
      const result = await editorial<Context>('article_context', { asset_id });
      setContext(result);
      setBody(result.untrusted_content);
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }
  async function propose(
    asset: Pick<Asset, 'source_id' | 'path' | 'version'>,
    text = body,
  ) {
    const { source_id, path, version } = asset;
    setBusy(true);
    setError('');
    try {
      setPublication(undefined);
      setReview(undefined);
      const plan = await editorial<{ plan_id: string }>('propose_changes', {
        source_id,
        path,
        version,
        body: text,
      });
      setContext(undefined);
      setBody('');
      setJobs(await request<Job[]>('review_queue'));
      setReview(await request<Review>('inspect_plan', plan.plan_id));
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }
  const [editing, setEditing] = useState('');
  const [choices, setChoices] = useState<Choice[]>([]);
  async function link(asset: Asset, article: string) {
    if (dirty) return;
    const other = choices.find((c) => c.article_id === article);
    if (
      !other ||
      !window.confirm(
        '将 ' +
          asset.source_id +
          '/' +
          asset.path +
          ' 与 ' +
          other.source_id +
          '/' +
          other.path +
          ' 视为同一篇文章？以后出版可能更新同一目标记录。',
      )
    )
      return;
    setBusy(true);
    try {
      await api('link_article', {
        selection: {
          article_id: article,
          previous: asset.article_id,
          asset_id: asset.asset_id,
          version: asset.version,
        },
      });
      await load();
    } catch (e) {
      setError(message(e));
      setBusy(false);
    }
  }
  const [connections, setConnections] = useState<string[]>([]);
  async function load(action?: string, id?: string) {
    if (!discard()) return;
    setContext(undefined);
    setBody('');
    setMatches(undefined);
    setQuery('');
    if (!action) {
      setJobs([]);
      setAssets([]);
      setChoices([]);
      setConnections([]);
      setSources([]);
      setSource('');
    }
    setError('');
    setPublication(undefined);
    setReview(undefined);
    setEditing('');
    setBusy(true);
    try {
      if (action === 'inspect_plan') {
        setReview(await request<Review>(action, id));
        return;
      }
      if (action) await request(action, id);
      setJobs(await request<Job[]>('review_queue'));
      setAssets(await request<typeof assets>('list_assets'));
      setChoices(await request<Choice[]>('identity_choices'));
      setConnections(await request<string[]>('list_connections'));
      setSources(await request<string[]>('discover_sources'));
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="review">
      <fieldset disabled={busy}>
        <h2>Agent · 内容库与审核</h2>
        <p>检索授权资料，接续修订。批准仅适用于当前草稿，出版须单独授权。</p>
        <button className="primary" onClick={() => load()}>
          刷新任务与资产
        </button>
        {error && (
          <p className="error" role="alert">
            {{
              unconfigured:
                '未设置 WORKBENCH_AGENT。请指定独立配置文件并重启桌面端。',
              conflict: '原稿已改变。请复制保留修订，再刷新并对照最新版本。',
              invalid_schema: '请检查文首的标题、日期、标签、slug 与草稿状态。',
            }[error] ?? error}
          </p>
        )}
        <p>MCP 连接 · {connections.join(' · ') || '—'}</p>
        {sources.length > 0 && (
          <details>
            <summary>从 Editor 创建独立草稿 · {content.title}</summary>
            <p>
              复制 Writing 正文和基础属性到可供 Agent
              读取的新提案。保留原稿，不覆盖现有文件。请先核对正文中的私密信息和图片路径。
            </p>
            <label>
              授权来源
              <select
                value={source}
                onChange={(e) => setSource(e.target.value)}
              >
                <option value="">请选择来源</option>
                {sources.map((id) => (
                  <option key={id}>{id}</option>
                ))}
              </select>
            </label>
            <button disabled={!source || !!dirty} onClick={handoff}>
              创建草稿提案
            </button>
          </details>
        )}
        {assets.length > 0 && (
          <details className="library">
            <summary>内容资产 ({assets.length})</summary>
            <form
              className="tools"
              onSubmit={(e) => {
                e.preventDefault();
                void search();
              }}
            >
              <input
                type="search"
                style={{ flex: 1 }}
                aria-label="检索全文"
                placeholder="搜索正文、标题或标签…"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
              <button>检索</button>
            </form>
            {matches && <p>{matches.length} 条匹配</p>}
            {(matches ?? assets).map((a) => (
              <div className="asset" key={a.asset_id}>
                <button onClick={() => openAsset(a.asset_id)}>
                  {a.title || a.path}
                  <small>
                    {a.visibility} · {a.source_id} / {a.path}
                    {a.tags.join(' · ')}
                  </small>
                </button>
                {editing !== a.asset_id ? (
                  <button
                    disabled={!!dirty}
                    onClick={() => setEditing(a.asset_id)}
                  >
                    关联文章
                  </button>
                ) : (
                  <select
                    aria-label={'关联文章 ' + a.path}
                    value=""
                    onChange={(e) => link(a, e.target.value)}
                  >
                    <option value="">关联已有文章…</option>
                    {choices
                      .filter((c) => c.article_id !== a.article_id)
                      .map((c, i) => (
                        <option key={i} value={c.article_id}>
                          {c.missing ? '历史 · ' : ''}
                          {c.source_id} / {c.path} · {c.article_id.slice(0, 8)}
                        </option>
                      ))}
                  </select>
                )}
              </div>
            ))}
          </details>
        )}
        {context && (
          <article>
            <h3>{context.asset.title || context.asset.path}</h3>
            <p>
              {context.asset.source_id} / {context.asset.path} ·{' '}
              {context.asset.visibility} · {context.asset.version.slice(0, 12)}
            </p>
            {(['backlinks', 'outgoing', 'representations'] as const).map(
              (k, i) =>
                context[k].length > 0 && (
                  <p key={k}>
                    {['反向链接', '引用', '同篇稿件'][i]}{' '}
                    {context[k].map((id) => (
                      <button key={id} onClick={() => openAsset(id)}>
                        {assets.find((a) => a.asset_id === id)?.path ?? id}
                      </button>
                    ))}
                  </p>
                ),
            )}
            <details>
              <summary>版本、引用与媒体</summary>
              <p>文章 ID · {context.asset.article_id}</p>
              <p>SHA-256 · {context.asset.version}</p>
              {[...context.asset.references, ...context.asset.media].map(
                (url, i) => (
                  <p key={i}>{url}</p>
                ),
              )}
              {context.checkpoints.map((j) => (
                <button
                  key={j.plan_id}
                  onClick={() => load('inspect_plan', j.plan_id)}
                >
                  {j.state} · {j.plan_id.slice(0, 8)}
                </button>
              ))}
            </details>
            {context.asset.visibility === 'draft' &&
            /^drafts\/posts\/[^/]+\.md$/.test(context.asset.path) ? (
              <>
                <label>
                  修订草稿
                  <textarea
                    className="revision"
                    value={body}
                    onChange={(e) => setBody(e.target.value)}
                  />
                </label>
                <button
                  className="primary"
                  disabled={!dirty}
                  onClick={() => propose(context.asset)}
                >
                  提交修订供审核
                </button>
              </>
            ) : (
              <pre>{body}</pre>
            )}
          </article>
        )}
        {!jobs.length && !busy && !error && (
          <p>刷新后选择草稿，查看修改内容。出版需要另行确认。</p>
        )}
        <div className="queue">
          {jobs.map((j) => (
            <div key={j.plan_id}>
              <button onClick={() => load('inspect_plan', j.plan_id)}>
                {j.state} · {j.path}
              </button>
            </div>
          ))}
        </div>
        {review && (
          <article>
            <h3>
              {review.plan.source_id} / {review.plan.path}
            </h3>
            <details>
              <summary>任务及版本信息</summary>
              <code>
                {review.plan_id} · {review.plan.version}
              </code>
            </details>
            <pre style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>
              {review.plan.diff.split('\n').map((line, i) => (
                <span
                  key={i}
                  className={
                    line.startsWith('+')
                      ? 'addition'
                      : line.startsWith('-')
                        ? 'deletion'
                        : ''
                  }
                >
                  {line}
                  {'\n'}
                </span>
              ))}
            </pre>
            {review.state === 'pending' && (
              <button onClick={() => load('approve', review.plan_id)}>
                批准此草稿
              </button>
            )}
            {['pending', 'approved'].includes(review.state) && (
              <button onClick={() => load('cancel_job', review.plan_id)}>
                取消任务
              </button>
            )}
            {['approved', 'writing'].includes(review.state) && (
              <button
                onClick={() =>
                  load(
                    review.state === 'writing' ? 'resume_job' : 'execute_plan',
                    review.plan_id,
                  )
                }
              >
                应用或恢复草稿
              </button>
            )}
            {['expired', 'conflict'].includes(review.state) && (
              <p>请重新读取当前文件，再提交新草稿。</p>
            )}
            {review.state === 'completed' &&
              review.plan.path.endsWith('.md') && (
                <>
                  <h3>出版到本地数字花园</h3>
                  <p>
                    请使用独立、干净的 Git
                    仓库。这里只核对候选内容。若站点要求分类或语言，请先在
                    Editor 补齐元数据并走人工出版。
                  </p>
                  <button onClick={() => publish(review.plan_id)}>
                    核对出版稿与任务状态
                  </button>
                  {busy && !publication && (
                    <p role="status">正在验证任务或构建站点，请稍候…</p>
                  )}
                  {publication && (
                    <div>
                      <p>目标 · {publication.target}</p>
                      {publication.confirmation && (
                        <>
                          <p>
                            候选内容构建、链接检查与产物审计通过。仍须独立运行整站检查。请在五分钟内确认。
                          </p>
                          <details>
                            <summary>导出页面 SHA-256</summary>
                            <code>{publication.artifact}</code>
                          </details>
                          <details>
                            <summary>查看构建页面 · 安全阅读版</summary>
                            <Preview
                              offline
                              html={publication.rendered ?? ''}
                            />
                          </details>
                          <pre>{publication.document}</pre>
                          <button
                            onClick={() => publish(review.plan_id, publication)}
                          >
                            授权将此版本写入本地发布目录
                          </button>
                        </>
                      )}
                      {publication.status && (
                        <p>
                          出版任务 · {publication.status}{' '}
                          {publication.error?.message}
                        </p>
                      )}
                      {publication.receipt != null && (
                        <details>
                          <summary>出版凭证</summary>
                          <pre>
                            {JSON.stringify(publication.receipt, null, 2)}
                          </pre>
                        </details>
                      )}
                    </div>
                  )}
                </>
              )}
          </article>
        )}
      </fieldset>
    </section>
  );
}
