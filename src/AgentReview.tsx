import { useState } from 'react';
import { api } from './api';

type Job = { plan_id: string; state: string };
type Review = Job & {
  plan: { source_id: string; path: string; diff: string; version: string };
};
function request<T>(action: string, planId?: string) {
  return api<T>('agent_review', { action, planId });
}
export function AgentReview() {
  const [jobs, setJobs] = useState<Job[]>([]);
  const [review, setReview] = useState<Review>();
  const [error, setError] = useState('');
  const [assets, setAssets] = useState<
    { asset_id: string; source_id: string; path: string }[]
  >([]);
  const [connections, setConnections] = useState<string[]>([]);
  async function load(action?: string, id?: string) {
    setError('');
    setReview(undefined);
    try {
      if (action === 'inspect_plan') {
        setReview(await request<Review>(action, id));
        return;
      }
      if (action) await request(action, id);
      setJobs(await request<Job[]>('review_queue'));
      setAssets(await request<typeof assets>('list_assets'));
      setConnections(await request<string[]>('list_connections'));
    } catch (e) {
      setError(String(e));
    }
  }
  return (
    <section>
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
            {a.source_id} / {a.path}
          </p>
        ))}
      </details>
      {jobs.map((j) => (
        <p key={j.plan_id}>
          <button onClick={() => load('inspect_plan', j.plan_id)}>
            {j.state} · {j.plan_id}
          </button>
        </p>
      ))}
      {review && (
        <article>
          <h3>
            {review.plan.source_id} / {review.plan.path}
          </h3>
          <code>{review.plan.version}</code>
          <pre style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>
            {review.plan.diff}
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
        </article>
      )}
    </section>
  );
}
