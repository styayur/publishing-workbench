"""Turn local public HTML samples into inert Garden test documents. No networking."""
from datetime import date
import hashlib
from html.parser import HTMLParser
import re


class TextBlocks(HTMLParser):
    def __init__(self):
        super().__init__()
        self.main = False
        self.tag = None
        self.parts = []

    def handle_starttag(self, tag, attrs):
        if tag == "main":
            self.main = True
        if self.main and tag in {"p", "h1", "h2", "h3", "li"}:
            self.tag = tag
            self.parts.append("")

    def handle_endtag(self, tag):
        if tag == "main":
            self.main = False
        if self.tag == tag:
            self.tag = None

    def handle_data(self, data):
        if self.main and self.tag:
            self.parts[-1] += data


def quote(text):
    # Only letters, digits, spaces and generated numeric entities enter MDX.
    return "> " + "".join(c if c.isalnum() or c == " " else f"&#{ord(c)};" for c in text)


def project(samples, root):
    dest = root / "published/posts"
    dest.mkdir(parents=True)
    result = []
    for page in sorted(samples.glob("*.html")):
        slug = page.stem
        assert re.fullmatch("[a-z]{2}(-[a-z0-9]+)+", slug) and len(slug) <= 80
        assert page.is_file() and not page.is_symlink()
        raw = page.read_bytes()
        parser = TextBlocks()
        parser.feed(raw.decode("utf8"))
        parser.close()
        parts = [" ".join(s.split()) for s in parser.parts if s.strip()]
        assert parts, slug
        body = "\n\n".join(map(quote, parts))
        doc = f"""---
title: "Public archive · {slug}"
slug: {slug}
date: "{date.today().isoformat()}"
status: "published"
description: "Plain text sample {slug}"
tags: ["archive", "{slug[:2]}"]
maturity: "evergreen"
---

{body}
"""
        assert len(doc.encode()) <= 524288
        (dest / f"{slug}.md").write_bytes(doc.encode())
        result.append(slug)
        print("Public sample", slug, sum(map(len, parts)), hashlib.sha256(raw).hexdigest())
    assert result
    return result
