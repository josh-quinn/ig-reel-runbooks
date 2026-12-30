// What happened in the app: a list by day with filters, and the tokens that AI work used. Uses the helpers of app.js.
"use strict";

const SIGNS = { folders: "folder", import: "refresh", question: "auto_awesome", prompt: "auto_awesome", plan: "auto_awesome", filing: "auto_awesome", runbook: "menu_book" };
const WORK = { question: "Questions to Ask AI", prompt: "Prompts and fuller runbooks", plan: "Folder plans", filing: "Folder suggestions", runbook: "New runbooks" };
const ONLY = [["", "All"], ["folders", "Folders"], ["imports", "Imports"], ["ai", "AI"], ["runbooks", "Runbooks"], ["problems", "Problems"]];
const SPANS = ["Today", "7 days", "30 days", "In all"];

// `from` is the section to go back to.
async function openActivity(push = true, from = state.activity ? state.activity.from : state.section) {
  if (runbooks()) await openSection("posts"); // a post opens in the panel of the Posts section
  Object.assign(state, { activity: { from, only: "", entries: [], totals: [], more: false }, asking: false, talk: null, reading: false, review: false, open: null, detail: null });
  state.selected.clear();
  if (push) history.pushState({ activity: from }, "");
  render();
  drawPanel();
  $("main").scrollTop = 0;
  await loadActivity();
  $("main").focus();
}

async function closeActivity() {
  const { from } = state.activity;
  state.activity = null;
  $("main").focus();
  await openSection(from, { open: null });
}

// The newest entries, or with `older` the ones that follow those on screen.
async function loadActivity(older = false) {
  const now = state.activity;
  if (older && (!now.more || now.busy)) return;
  const only = now.only;
  now.busy = true;
  try {
    const query = new URLSearchParams({ only, ...(older && { before: now.entries.at(-1).id }) });
    const { entries, totals } = await api(`/api/activity?${query}`);
    if (state.activity !== now || now.only !== only) return; // the owner has gone on
    now.entries = older ? [...now.entries, ...entries] : entries;
    now.more = entries.length > 0;
    now.loaded = true;
    if (totals) now.totals = totals;
    drawActivity();
  } catch (error) {
    fail(error);
  } finally {
    now.busy = false;
  }
}

const atTime = (seconds) => new Date(seconds * 1000).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
const short = (n) => n.toLocaleString("en", { notation: "compact", maximumFractionDigits: 1 });

function entryRow({ at, kind, title, detail, failed, used, post, question }, withPost = true) {
  return h("li", { className: failed ? "entry failed" : "entry" },
    icon(failed ? "block" : SIGNS[kind]),
    h("div", { className: "what" },
      h("p", { className: "name" }, title, failed && h("span", { className: "error" }, " failed")),
      detail && h("p", { className: failed ? "error" : "muted" }, detail),
      withPost && post && h("button", { className: "about-post", title: "Open this post", "data-key": `about ${at} ${post.id}`, onclick: () => open(post.id) }, `${by(post)}: ${titleOf(post)}`),
      question && h("button", { className: "about-post", title: "Open this conversation", "data-key": `about ${at} question`, onclick: () => openAsk(question.conversation, true, state.activity.from) }, question.text),
      used && usedLine(used)),
    h("time", { title: when(at), dateTime: new Date(at * 1000).toISOString() }, withPost ? atTime(at) : day(at)));
}

function totalsTable(totals) {
  if (!totals.length) return null;
  const cell = ({ requests, input, output }) => h("td", { title: requests ? `${plural(requests, "request")}. ${plural(input, "token")} in, ${output.toLocaleString()} out.` : "" },
    requests ? `${short(input)} in, ${short(output)} out` : "");
  const all = SPANS.map((_, i) => totals.reduce((sum, { spans }) => ({ requests: sum.requests + spans[i].requests, input: sum.input + spans[i].input, output: sum.output + spans[i].output }), { requests: 0, input: 0, output: 0 }));
  return h("section", { className: "totals", ariaLabel: "Tokens used by AI" },
    h("table", {},
      h("thead", {}, h("tr", {}, h("th", { scope: "col" }, "Tokens"), ...SPANS.map((name) => h("th", { scope: "col" }, name)))),
      h("tbody", {}, ...totals.map(({ kind, spans }) => h("tr", {}, h("th", { scope: "row" }, WORK[kind] ?? kind), ...spans.map(cell)))),
      totals.length > 1 && h("tfoot", {}, h("tr", {}, h("th", { scope: "row" }, "Together"), ...all.map(cell)))));
}

function drawActivity() {
  const { only, entries, totals, loaded } = state.activity;
  const days = Object.entries(Object.groupBy(entries, ({ at }) => day(at)));
  const nothing = only === "problems" ? "Nothing went wrong." : only ? "Nothing of this kind has happened yet." : "Nothing has happened yet.";
  draw($("main"), h("div", { className: "activity" },
    h("div", { className: "heading" }, h("h2", {}, "Activity")),
    totalsTable(totals),
    h("div", { className: "only", role: "group", ariaLabel: "Show" }, ...ONLY.map(([key, name]) => h("button", {
      className: "soft", ariaPressed: String(only === key), "data-key": `only ${key}`,
      onclick: () => { state.activity.only = key; loadActivity(); },
    }, name))),
    ...days.map(([name, list]) => h("section", {}, h("h3", { className: "label" }, name), h("ul", {}, ...list.map((entry) => entryRow(entry))))),
    loaded && !entries.length && h("p", { className: "muted" }, nothing)));
  fillActivity();
}

// More entries come before the owner reaches the end.
function fillActivity() {
  const main = $("main");
  if (state.activity && main.scrollTop + 2 * main.clientHeight > main.scrollHeight) loadActivity(true);
}

// What happened to one post, in its panel.
const historySection = (entries) => entries.length > 0 && h("section", {}, h("details", {
  className: "more-text history", open: state.expanded.has("history"),
  ontoggle: (e) => { state.expanded[e.target.open ? "add" : "delete"]("history"); },
}, h("summary", { "data-key": "more history" }, `History (${entries.length})`, icon("expand_more")), h("ul", {}, ...entries.map((entry) => entryRow(entry, false)))));

document.querySelector("main").addEventListener("scroll", fillActivity);
