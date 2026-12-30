// The Runbooks section: its rows, side panel and full view. Uses the helpers of app.js, which runs last.
"use strict";

const words = (value) => value.replaceAll("-", " ");
// Type, topics and tags, each once. A click shows every runbook that has it.
function marks(runbook, most = Infinity, inRow = false) {
  return [...new Set([runbook.type, ...runbook.topics, ...runbook.tags])].filter(Boolean).slice(0, most).map((value) => h("button", {
    className: "tag", title: `Show all runbooks with ${words(value)}`, "data-key": `mark ${runbook.id} ${value}`,
    // Rows would be hard to walk through with four more stops each. The panel has the same buttons.
    ...(inRow && { tabIndex: -1 }),
    onclick: (e) => { e.stopPropagation(); showMarked(value === runbook.type ? "type" : "tag", value); },
    ondblclick: (e) => e.stopPropagation(),
  }, words(value)));
}

async function showMarked(filter, value) {
  await openSection("runbooks", { ...Object.fromEntries(["group", "text", "type", "tag", "date"].map((key) => [key, ""])), [filter]: value });
  $("main").scrollTop = 0;
  say(`${plural(state.posts.length, "runbook")} with ${words(value)}.`);
}

/* List and filters */

function runbookRow(runbook) {
  return item(runbook, "runbook", picture(runbook),
    h("div", { className: "about" },
      titleButton(runbook),
      h("p", { className: "summary" }, runbook.summary),
      h("div", { className: "marks" }, ...marks(runbook, 4, true))),
    h("div", { className: "when" }, h("span", {}, by(runbook)), h("span", { className: "date" }, savedOn(runbook))));
}

const SINCE = { 30: "Past month", 90: "Past 3 months", 365: "Past year" };
const savedIn = (runbook, date) => (date in SINCE ? Date.now() / 1000 - runbook.saved_at < date * 86400 : year(runbook) === date);
const year = (runbook) => String(new Date(runbook.saved_at * 1000).getFullYear());

const FILTERS = [
  ["type", "Type", (r, value) => r.type === value],
  ["tag", "Tag", (r, value) => r.topics.includes(value) || r.tags.includes(value)],
  ["date", "Saved date", savedIn],
];
const filtered = (runbooks) => FILTERS.reduce((left, [key, , fits]) => (state[key] ? left.filter((r) => fits(r, state[key])) : left), runbooks);

function drawFilters() {
  const count = (values) => {
    const found = new Map();
    for (const value of values) found.set(value, (found.get(value) ?? 0) + 1);
    return [...found].sort(([a], [b]) => a.localeCompare(b)).map(([value, n]) => [value, `${words(value)} (${n})`]);
  };
  const all = state.all;
  const options = {
    type: count(all.map((r) => r.type)),
    tag: [["Topics", (r) => r.topics], ["Tags", (r) => r.tags]].map(([label, of]) =>
      h("optgroup", { label }, ...count(all.flatMap(of)).map(([value, name]) => h("option", { value }, name)))),
    date: [...Object.entries(SINCE), ...count(all.map(year)).reverse()],
  };
  draw($("#filters"), ...FILTERS.map(([key, name]) => {
    const now = state[key];
    const set = (value) => { state[key] = value === "any" ? "" : value; state.posts = filtered(state.all); render(); };
    const control = choose(now ? SINCE[now] ?? words(now) : name, null, [...(now ? [["any", `Any ${name.toLowerCase()}`]] : []), ...options[key]], set, "expand_more");
    control.classList.toggle("on", Boolean(now));
    control.querySelector("select").ariaLabel = `Filter by ${name.toLowerCase()}. Now ${now ? words(SINCE[now] ?? now) : "any"}`;
    control.querySelector("select").dataset.key = `filter ${key}`;
    return control;
  }));
}

/* The text of a runbook */

// One tab for each action, and the text before the first of them.
function tabsOf(text) {
  const tabs = [];
  const intro = [];
  let fenced = false;
  for (const line of text.split("\n")) {
    if (line.trim().startsWith("```")) fenced = !fenced;
    const name = !fenced && line.match(/^#{2,3}\s+(?:Tab:\s*)?(.+)/)?.[1];
    if (name) tabs.push({ name: name.trim(), lines: [] });
    else (tabs.at(-1)?.lines ?? intro).push(line);
  }
  return { intro: intro.join("\n"), tabs };
}

// The labelled parts of a tab. The numbered steps have no label of their own.
function partsOf(lines) {
  const parts = [{ name: "", lines: [] }];
  let fenced = false;
  for (const line of lines) {
    if (line.trim().startsWith("```")) fenced = !fenced;
    const label = !fenced && line.match(/^\**(Time|First action|Check it worked|Gotchas):\**\s*(.*)/i);
    if (label) parts.push({ name: label[1], lines: [label[2]] });
    else if (!fenced && /^1[.)]\s/.test(line) && ["", "Time", "First action"].includes(parts.at(-1).name)) parts.push({ name: "Steps", lines: [line] });
    else parts.at(-1).lines.push(line);
  }
  return parts.filter((part) => part.lines.some((line) => line.trim()));
}

const labelled = (name, ...content) => h("section", { className: `part ${name.toLowerCase().replaceAll(" ", "-")}` },
  name && name !== "Time" && h("h3", { className: "label" }, name), ...content);

function steps(text) {
  const { intro, tabs } = tabsOf(text);
  const before = intro.trim() && labelled("", h("div", { className: "answer" }, ...markdown(intro, true)));
  if (!tabs.length) return [before];
  const now = Math.min(state.tab, tabs.length - 1);
  const show = (index) => {
    state.tab = (index + tabs.length) % tabs.length;
    drawPanel();
    document.querySelector(".tabs [aria-selected=true]").focus({ preventScroll: true });
  };
  return [before,
    h("div", {
      className: "tabs", role: "tablist", ariaLabel: "Actions",
      onkeydown: (e) => {
        const to = { ArrowRight: now + 1, ArrowLeft: now - 1, Home: 0, End: tabs.length - 1 }[e.key];
        if (to === undefined) return;
        e.preventDefault();
        show(to);
      },
    }, ...tabs.map(({ name }, i) => h("button", {
      role: "tab", id: `tab-${i}`, "data-key": `tab ${i}`, ariaSelected: String(i === now), tabIndex: i === now ? 0 : -1, "aria-controls": "tab-panel",
      onclick: () => show(i),
    }, `${i + 1} ${name}`))),
    h("div", { className: "tab", role: "tabpanel", id: "tab-panel", "aria-labelledby": `tab-${now}` },
      ...partsOf(tabs[now].lines).map(({ name, lines }) => labelled(name,
        name === "Time" ? h("p", {}, "Time: ", h("span", {}, lines.join(" ").trim()))
        : h("div", { className: "answer" }, ...markdown(lines.join("\n"), true)))))];
}

async function copyPrompt(id) {
  try {
    const { prompt } = await api(`/api/runbook/${id}/prompt`);
    await navigator.clipboard.writeText(prompt);
    say("Develop prompt copied. Paste it into Claude or another assistant.");
  } catch (error) {
    fail(error);
  }
}

async function develop(id) {
  try {
    await api(`/api/runbook/${id}/develop`, {});
    await loadAi();
  } catch (error) {
    fail(error);
  }
}

/* Side panel */

function drawRunbookPanel() {
  const { runbook, text, post, related } = state.detail;
  draw($("aside"),
    panelHead(post, closePanel),
    h("div", { className: "panel-body brief" },
      h("div", { className: "lead" }, picture(runbook), h("h2", { tabIndex: -1, "data-key": "heading" }, runbook.title)),
      h("p", { className: "caption" }, runbook.summary),
      h("div", { className: "marks" }, ...marks(runbook)),
      ...steps(text.steps),
      foldersSection(runbook),
      relatedSection(related)),
    h("div", { className: "panel-foot" },
      h("button", { className: "primary", onclick: () => read(runbook.id) }, "Open full view"),
      h("button", { className: "soft", onclick: () => copyPrompt(runbook.id) }, "Copy develop prompt")));
}

/* Full view */

// `from` is the section to go back to.
function read(id, from = "runbooks") {
  if (state.open !== id) reset(id);
  Object.assign(state, { reading: true, from, scroll: $("main").scrollTop, beside: innerWidth > 1240 });
  history.pushState({ reading: id, from }, "");
  render();
  $("main").replaceChildren();
  $("main").focus();
  if (state.detail?.runbook?.id === id) drawPanel();
  return loadPanel();
}

async function stopReading() {
  state.reading = false;
  const id = state.open;
  if (state.from === "posts") await openSection("posts");
  else {
    render();
    drawPanel();
    $("main").scrollTop = state.scroll;
  }
  reveal(id, "nearest");
}

function reveal(id, block) {
  const found = document.querySelector(`article[data-id="${id}"]`);
  found?.scrollIntoView({ block });
  found?.querySelector(".title").focus({ preventScroll: true });
}

async function showPost(id) {
  await openSection("posts", { open: id, group: "", text: "", kind: "" });
  reveal(id, "center");
}

function versions(results, shown) {
  const pick = (id) => { Object.assign(state, { version: id, tab: 0 }); drawPanel(); };
  const button = (id, text) => h("button", { "data-key": `version ${id}`, ariaPressed: String((shown?.id ?? null) === id), onclick: () => pick(id) }, text);
  return h("div", { className: "versions", role: "group", ariaLabel: "Version" },
    button(null, "Original"),
    ...results.toReversed().map((r, i) => button(r.id, `Fuller ${results.length > 1 ? `${i + 1}, ` : "version, "}${day(r.created_at)}`)));
}

function more(name, text) {
  return text.trim() && h("details", {
    className: "more-text", open: state.expanded.has(name),
    ontoggle: (e) => { e.target.open ? state.expanded.add(name) : state.expanded.delete(name); },
  }, h("summary", { "data-key": `more ${name}` }, name, icon("expand_more")), h("p", {}, text));
}

function drawReading() {
  const { runbook, text, post, comments, results } = state.detail;
  const { status } = state.ai;
  const fuller = results.find((r) => r.id === state.version);
  const writing = status.prompts.some(([id, label]) => id === runbook.id && label === "Fuller runbook");
  const back = state.from === "posts" ? "Back to the post" : currentGroup()?.path ?? (state.group ? "Unsorted" : "All runbooks");
  const [title, ...lines] = fuller ? fuller.text.split("\n") : [];
  const links = text.links.filter((link) => /^https?:\/\//.test(link));
  const move = chooseGroup("Move to folder", null, [], (id) => place([runbook.id], id, true));
  move.classList.add("soft");
  draw($("main"), h("div", { className: "reading" },
    h("div", { className: "reading-bar" },
      h("button", { className: "back", title: "Back (Esc)", onclick: () => history.back() }, icon("arrow_upward", "left"), h("span", {}, back)),
      h("button", { className: "primary", disabled: writing, title: "One request to Claude, using your own Claude account", onclick: () => develop(runbook.id) }, icon("auto_awesome"), "Develop with AI"),
      h("button", { className: "soft", title: "Copy the develop prompt", onclick: () => copyPrompt(runbook.id) }, "Copy prompt"),
      move,
      h("button", { className: "soft", "data-key": "beside", onclick: () => { state.beside = !state.beside; drawPanel(); } }, state.beside ? "Hide post" : "Show post")),
    h("div", { className: "reading-title" },
      h("h2", {}, runbook.title),
      h("p", {}, `${by(runbook)}, saved ${savedOn(runbook)}`),
      h("div", { className: "marks" }, ...marks(runbook))),
    labelled("Overview", h("div", { className: "answer" }, ...markdown(text.overview, true))),
    links.length > 0 && labelled("Links", ...links.map((link) => h("p", {}, outside(link)))),
    status.errors[runbook.id] && h("p", { className: "error", role: "alert" }, status.errors[runbook.id]),
    writing && h("div", { className: "result running", role: "status" }, "Claude is writing a fuller version. The original stays.", h("button", { onclick: stop }, "Stop")),
    results.length > 0 && versions(results, fuller),
    fuller && usedLine(fuller.used),
    fuller && h("div", { className: "version" },
      h("h3", {}, title.replace(/^#+\s*|\*\*/g, "")),
      h("button", { onclick: () => copy(fuller.text) }, "Copy"),
      h("button", { onclick: () => deleteAnswer(fuller.id, "Delete this version?", "This cannot be undone. The original stays.") }, "Delete")),
    ...steps(fuller ? lines.join("\n") : text.steps),
    h("div", { className: "sources" }, more("Transcript", text.transcript), more("Text on screen", text.on_screen), more("Original caption", post.caption))));
  const aside = $("aside");
  aside.hidden = !state.beside;
  if (!state.beside) return aside.replaceChildren(); // a hidden player would go on playing
  drawAround(aside, post,
    panelHead(post, () => { state.beside = false; drawPanel(); }),
    captionSection(post),
    h("section", {}, h("button", { className: "soft", onclick: () => showPost(post.id) }, icon("bookmarks"), "Show in Posts")),
    commentsSection(comments));
}
