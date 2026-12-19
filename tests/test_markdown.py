from reel_runbooks.markdown import to_html


def test_headings_paragraphs_and_bold():
    assert to_html("## Title\n**Time:** ~5 min") == "<h2>Title</h2>\n<p><strong>Time:</strong> ~5 min</p>"


def test_bullet_and_numbered_lists_with_start():
    assert to_html("- a\n- b") == "<ul><li>a</li><li>b</li></ul>"
    assert to_html("1. a\n2. b") == '<ol start="1"><li>a</li><li>b</li></ol>'
    assert '<ol start="2">' in to_html("1. a\n\n```\nx\n```\n2. b")


def test_fenced_code_is_escaped_and_not_formatted():
    html = to_html("```sh\nbrew install **x** <y>\n```")
    assert '<pre><code>brew install **x** &lt;y&gt;\n</code></pre>' in html
    assert "<strong>" not in html


def test_inline_code_and_links():
    html = to_html("Run `a <b>` now")
    assert '<span class="ic"><code>a &lt;b&gt;</code><button type="button" class="copy"' in html
    assert html.startswith("<p>Run ") and html.endswith(" now</p>")
    assert '<a href="https://x.dev/a" target="_blank" rel="noopener noreferrer">docs</a>' in to_html("[docs](https://x.dev/a)")
    assert '<a href="../transcripts/a.txt">t</a>' in to_html("[t](../transcripts/a.txt)")


def test_everything_is_escaped_and_unsafe_links_are_dead():
    html = to_html('<script>alert(1)</script> **<i>**')
    assert "<script>" not in html and "&lt;script&gt;" in html
    assert "javascript:" not in to_html("[x](javascript:alert(1))")
    assert "<a" not in to_html('[x](" onerror="a)')


def test_fenced_block_is_a_code_box_with_a_copy_button():
    html = to_html("```sh\nbrew install x\n```")
    assert html.startswith('<div class="code"><pre><code>brew install x\n</code></pre>')
    assert html.count('<button type="button" class="copy" aria-label="Copy"') == 1
    assert html.count('class="code"') == 1
    two = to_html("```\na\n```\n```\nb\n```")
    assert two.count('class="copy"') == 2


def test_bare_urls_become_links():
    html = to_html("See https://github.com/a/b?x=1&y=2, and (http://x.dev/p).")
    assert '<a href="https://github.com/a/b?x=1&amp;y=2" target="_blank" rel="noopener noreferrer">https://github.com/a/b?x=1&amp;y=2</a>,' in html
    assert '<a href="http://x.dev/p" target="_blank" rel="noopener noreferrer">http://x.dev/p</a>).' in html
    assert to_html("- go to https://a.dev now").count("<a ") == 1
    assert to_html("**https://a.dev**").count("<a ") == 1


def test_urls_in_code_are_not_linked_and_markdown_links_are_not_doubled():
    assert "<a" not in to_html("```\ngit clone https://github.com/a/b\n```")
    assert "<a" not in to_html("run `curl https://a.dev`")
    assert to_html("[site](https://a.dev) and https://a.dev").count("<a ") == 2


def test_urls_stay_safe():
    html = to_html('https://a.dev/"onmouseover="x <b>')
    assert "<b>" not in html and 'onmouseover="x' not in html
    assert "javascript:" not in to_html("javascript:alert(1) and [x](javascript:alert(1))") .replace("javascript:alert(1) and", "")
    assert "<a" not in to_html("javascript:alert(1)")


def test_html_comment_lines_are_ignored_but_kept_inside_code():
    assert to_html("<!-- tab -->\nhello\n<!-- /tab -->") == "<p>hello</p>"
    assert "hello" in to_html("hello <!-- x --> there") and "&lt;!--" not in to_html("hello <!-- x --> there")
    assert "&lt;!-- keep --&gt;" in to_html("```\n<!-- keep -->\n```")


def test_single_word_inline_code_has_no_copy_button():
    html = to_html("The `-g` flag installs `last30days` for you, or run `npx skills add x -g`")
    assert "<code>-g</code>" in html and "<code>last30days</code>" in html
    assert '<span class="ic"><code>npx skills add x -g</code><button' in html
    assert html.count('class="copy"') == 1
