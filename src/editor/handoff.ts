import type { Content } from '../models';
import { stringify } from 'yaml';

// Copy only fields supported by the draft contract. Do not transfer local paths,
// ownership flags, publication receipts or the desktop article's identity.
export function draftCopy(content: Content, today: string) {
  const { title, slug, summary, tags, metadata, body } = content;
  if (
    content.format !== 'markdown' ||
    (metadata.content_kind ?? 'Writing') !== 'Writing'
  )
    throw Error('仅支持 Markdown 格式的 Writing 稿件。');
  if (
    !title.trim() ||
    !summary.trim() ||
    !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(slug)
  )
    throw Error('请先在编辑器填写标题、摘要和小写英文或数字组成的 slug。');
  const fields = {
    title,
    slug,
    date: metadata.date || today,
    status: 'draft',
    description: summary,
    tags: tags.filter(Boolean),
  };
  return {
    path: 'drafts/posts/' + slug + '.md',
    version: 'new',
    body: ['---', stringify(fields).trimEnd(), '---', body].join('\n'),
  };
}
