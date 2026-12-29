import DOMPurify from 'dompurify';
export function Preview({
  html,
  warnings = [],
  offline = false,
}: {
  html: string;
  warnings?: string[];
  offline?: boolean;
}) {
  // Remove fetch and navigation surfaces before parsing in the sandbox.
  const safe = offline
    ? DOMPurify.sanitize(html, {
        ALLOWED_TAGS: [
          'main',
          'article',
          'section',
          'p',
          'h1',
          'h2',
          'h3',
          'h4',
          'h5',
          'h6',
          'strong',
          'em',
          'del',
          'ol',
          'ul',
          'li',
          'hr',
          'br',
          'code',
          'pre',
          'blockquote',
          'a',
          'table',
          'thead',
          'tbody',
          'th',
          'tr',
          'td',
          'sup',
          'sub',
        ],
        ALLOWED_ATTR: [],
      })
    : DOMPurify.sanitize(html, {
        FORBID_TAGS: ['style', 'form', 'iframe', 'svg', 'math'],
        FORBID_ATTR: ['srcset', 'style', 'href', 'action'],
      });
  const document = `<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${offline ? "'none'" : 'data:'}; style-src 'unsafe-inline'"><style>body{font:17px/1.8 system-ui,'Microsoft YaHei',sans-serif;overflow-wrap:anywhere;color:#24272e;max-width:720px;margin:30px auto;padding:0 24px}h1,h2,h3{line-height:1.4;letter-spacing:-.03em}h1{font-size:1.65em}h2{font-size:1.28em}img{max-width:100%}pre{white-space:pre-wrap;background:#edf3f6;padding:15px}table{border-collapse:collapse}td,th{border:1px solid #ccd7df;padding:8px}blockquote{margin:18px 0;border-left:3px solid #285fc4;padding:1px 16px;background:#f5f6f8;color:#43587b}a{color:#285fc4}</style></head><body>${safe}</body></html>`;
  return (
    <>
      {warnings.map((w) => (
        <p key={w} className="notice">
          {w}
        </p>
      ))}
      <iframe
        title="文章预览"
        className="article-preview"
        sandbox=""
        srcDoc={document}
      />
    </>
  );
}
