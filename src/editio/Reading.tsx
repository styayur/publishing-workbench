import { marked } from 'marked';
import { Preview } from '../preview/Preview';
export default function Reading({
  body,
  html,
}: {
  body?: string;
  html?: string;
}) {
  return (
    <Preview
      offline
      html={html ?? marked.parse(body ?? '', { async: false })}
    />
  );
}
