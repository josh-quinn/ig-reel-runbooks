"""A tiny markdown to HTML converter for notes: headings, lists, fenced code, bold, inline code, links.

Everything is HTML-escaped first; only the constructs above are turned back into tags. Bare http(s) URLs become
links, HTML comment markers are dropped, and every fenced block gets a copy button."""
import html
import re

COMMENT = re.compile(r"<!--.*?-->")
# One pass over escaped text: a markdown link, or a bare URL (stops at the first other entity or space).
LINK_OR_URL = re.compile(r"\[([^\]]+)\]\(([^)\s]+)\)|(https?://(?:[^\s<>&]|&amp;)+)")
BOLD = re.compile(r"\*\*(.+?)\*\*")
SAFE_URL = re.compile(r"(https?://|[^:]*$)")
TRAILING = ".,;:!?)]"
COPY_ICON = ('<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><rect x="5" y="5" width="9" height="9" rx="1.5" '
             'fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M3 11V3h8" fill="none" stroke="currentColor" '
             'stroke-width="1.5"/></svg>')


def _anchor(url: str, label: str) -> str:
    external = html.unescape(url).startswith(("http://", "https://"))
    extra = ' target="_blank" rel="noopener noreferrer"' if external else ""
    return f'<a href="{url}"{extra}>{label}</a>'


def _link(match: re.Match) -> str:
    label, url, bare = match.groups()
    if bare:
        trail = ""
        while bare[-1] in TRAILING:
            bare, trail = bare[:-1], bare[-1] + trail
        return _anchor(bare, bare) + trail
    return _anchor(url, label) if SAFE_URL.match(html.unescape(url)) else label


COPY_BUTTON = f'<button type="button" class="copy" aria-label="Copy" title="Copy">{COPY_ICON}<span class="tip" role="status"></span></button>'


def _inline(text: str) -> str:
    parts = html.escape(COMMENT.sub("", text), quote=True).split("`")
    out = []
    for i, part in enumerate(parts):
        if i % 2 == 1 and i < len(parts) - 1:
            out.append(f'<span class="ic"><code>{part}</code>{COPY_BUTTON}</span>' if " " in part.strip() else f"<code>{part}</code>")
        else:
            out.append(BOLD.sub(r"<strong>\1</strong>", LINK_OR_URL.sub(_link, part)))
    return "".join(out) if len(parts) % 2 == 1 else html.escape(text, quote=True)


def _code_box(code: list[str]) -> str:
    text = html.escape("".join(c + "\n" for c in code))
    return (f'<div class="code"><pre><code>{text}</code></pre>'
            f'{COPY_BUTTON}</div>')


def to_html(markdown: str) -> str:
    blocks: list[str] = []
    list_tag, items = "", []

    def close_list() -> None:
        nonlocal list_tag, items
        if list_tag:
            start = f' start="{items[0][0]}"' if list_tag == "ol" else ""
            body = "".join(f"<li>{_inline(text)}</li>" for _, text in items)
            blocks.append(f"<{list_tag}{start}>{body}</{list_tag}>")
        list_tag, items = "", []

    lines = iter(markdown.splitlines())
    for line in lines:
        if line.lstrip().startswith("```"):
            close_list()
            code = []
            for inner in lines:
                if inner.lstrip().startswith("```"):
                    break
                code.append(inner)
            blocks.append(_code_box(code))
            continue
        line = COMMENT.sub("", line)
        if match := re.match(r"(#{1,4}) (.+)", line):
            close_list()
            level = len(match.group(1))
            blocks.append(f"<h{level}>{_inline(match.group(2))}</h{level}>")
        elif match := re.match(r"(?:(-)|(\d+)\.) (.+)", line):
            tag = "ul" if match.group(1) else "ol"
            if tag != list_tag:
                close_list()
                list_tag = tag
            items.append((match.group(2), match.group(3)))
        elif line.strip():
            close_list()
            blocks.append(f"<p>{_inline(line.strip())}</p>")
    close_list()
    return "\n".join(blocks)
