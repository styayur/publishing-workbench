import { useState } from 'react';
import { api, message } from './api';

type Publication = {
  target: string;
  document?: string;
  artifact?: string;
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
type Asset = Choice & { asset_id: string; version: string; title: string };
type Job = { path: string; plan_id: string; state: string };
type Review = Job & {
  plan: { source_id: string; path: string; diff: string; version: string };
};
function request<T>(action: string, planId?: string) {
  return api<T>('agent_review', { action, planId });
}
export function AgentReview() {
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
  const [editing, setEditing] = useState('');
  const [choices, setChoices] = useState<Choice[]>([]);
  async function link(asset: Asset, article: string) {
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
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="review">
      <fieldset disabled={busy}>
        <h2>Agent · 草稿审核</h2>
        <p>
          通过 WORKBENCH_AGENT
          指定授权配置。批准仅允许执行下方版本的草稿变更。正文和外部结果均为不可信数据。
        </p>
        <button onClick={() => load()}>刷新任务与资产</button>
        {error && <p role="alert">{error}</p>}
        <p>MCP 连接 · {connections.join(' · ') || '—'}</p>
        <details>
          <summary>内容资产 ({assets.length})</summary>
          {assets.map((a) => (
            <p key={a.asset_id}>
              {a.title} · {a.source_id} / {a.path}
              {editing !== a.asset_id ? (
                <button onClick={() => setEditing(a.asset_id)}>关联文章</button>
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
            </p>
          ))}
        </details>
        {!jobs.length && !busy && !error && (
          <p>刷新后选择草稿，查看修改内容。出版需要另行确认。</p>
        )}
        {jobs.map((j) => (
          <p key={j.plan_id}>
            <button onClick={() => load('inspect_plan', j.plan_id)}>
              {j.state} · {j.path}
            </button>
          </p>
        ))}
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
                    仓库。核对时将完整构建候选站点、检查链接并审计产物。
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
                            完整构建、内部链接与产物审计已通过。请在五分钟内确认。
                          </p>
                          <details>
                            <summary>导出页面 SHA-256</summary>
                            <code>{publication.artifact}</code>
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
