// No framework. Post text and AI answers come from strangers, so they only ever reach the page as text, never as HTML.
"use strict";

const $ = (selector) => document.querySelector(selector);
// What each section keeps for itself. `best` puts the best match first while searching runbooks.
const START = { group: "", kind: "", type: "", tag: "", date: "", text: "", sort: "saved:desc", best: true, open: null };
const state = {
  section: "posts", ...START, view: localStorage.getItem("view") === "list" ? "list" : "grid",
  // `all` is what the server found, `posts` is what the filters leave of it. In the Runbooks section both hold runbooks.
  all: [], posts: [], groups: [], totals: {}, selected: new Set(), last: null,
  here: new Set(), closed: new Set(JSON.parse(localStorage.getItem("closed") || "[]")), renaming: null,
  detail: null, draft: "", shown: null,
  reading: false, from: "runbooks", beside: true, scroll: 0, tab: 0, version: null, expanded: new Set(),
  // Questions to the library: whether that view is open, its conversation, all conversations, and the text being typed.
  activity: null, asking: false, askedFrom: null, talk: null, talks: [], question: "",
  ai: { asking: { running: false }, status: { prompts: [], organising: null, errors: {} }, making: { queue: [], step: "", made: [], failed: {}, ended: null }, updating: {}, proposals: [], plans: {}, presets: [] },
  // The review of a plan: its answer, the open rows, the row with the focus in each tree, and the one being renamed.
  review: false, plan: null, unfolded: new Set(), twig: {}, naming: null, seen: null,
};

const SORTS = {
  "saved:desc": "Date saved: Newest", "saved:asc": "Date saved: Oldest", "title:asc": "Caption: A to Z", "title:desc": "Caption: Z to A",
  "creator:asc": "Creator: A to Z", "creator:desc": "Creator: Z to A", "kind:asc": "Type: A to Z", "kind:desc": "Type: Z to A",
  "group:asc": "Folder: A to Z", "group:desc": "Folder: Z to A",
};

const runbooks = () => state.section === "runbooks";
// Whether the items on screen are runbooks. The Runbooks section also lists the videos that have none.
const showsRunbooks = () => runbooks() && !unmade();
const noun = () => (runbooks() ? "runbook" : "post");
const sortNames = () => {
  if (!showsRunbooks()) return SORTS;
  const names = Object.entries(SORTS).filter(([key]) => !key.startsWith("kind")).map(([key, name]) => [key, name.replace("Caption", "Title")]);
  return Object.fromEntries([...(state.text.trim() ? [["match", "Best match"]] : []), ...names]);
};
const sortNow = () => (showsRunbooks() && state.text.trim() && state.best ? "match" : state.sort);

// The first match gives a folder its icon, until the owner picks one.
const GROUP_ICONS = [
  [/\b(code|coding|dev|software|program|terminal|git|ai|tech)/i, "code"],
  [/\b(food|recipe|cook|bak|eat|restaurant|meal|coffee|drink)/i, "restaurant"],
  [/\b(travel|trip|flight|holiday|places)/i, "flight"],
  [/\b(music|song|audio|dj|guitar|vinyl)/i, "music_note"],
  [/\b(house|home|interior|furniture|decor|kitchen|bathroom|apartment)/i, "home"],
  [/\b(surf|wave)/i, "surfing"],
  [/\b(outdoor|hik|mountain|nature)/i, "terrain"],
  [/\b(making|maker|diy|build|tools)/i, "construction"],
  [/\b(sail|boat)/i, "sailing"],
  [/\b(plant|garden)/i, "potted_plant"],
  [/\b(fitness|gym|workout|exercise|yoga|stretch|run)/i, "fitness_center"],
  [/\b(work|job|career|business|money|finance)/i, "work"],
  [/\b(learn|study|school|course|education)/i, "school"],
  [/\b(art|design|draw|paint|craft)/i, "palette"],
  [/\b(gift|present)/i, "redeem"],
  [/\b(hair|barber)/i, "content_cut"],
  [/\b(pet|dog|cat|animal)s?\b/i, "pets"],
  [/\b(funny|humou?r|meme|laugh)/i, "mood"],
  [/\b(fashion|cloth|outfit|style|wear)/i, "checkroom"],
  [/\b(book|read)/i, "menu_book"],
  [/\b(party|event|wedding|birthday)/i, "celebration"],
  [/\b(photo|camera)/i, "photo_camera"],
  [/\b(love|favou?rite|relationship)/i, "favorite"],
];
const PICKER = [
  "terrain", "forest", "surfing", "flight", "camping", "directions_bike", "restaurant", "local_cafe", "home", "potted_plant",
  "code", "terminal", "music_note", "headphones", "palette", "photo_camera", "menu_book", "fitness_center", "shopping_bag",
  "work", "lightbulb", "star", "favorite", "folder",
];
const groupIcon = ({ icon, name }) => (icon && Object.hasOwn(ICONS, icon) ? icon : GROUP_ICONS.find(([words]) => words.test(name))?.[1] ?? "folder");

function icon(name, className = "") {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 -960 960 960");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", className);
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", ICONS[name]);
  svg.append(path);
  return svg;
}

function h(tag, props = {}, ...children) {
  const element = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key.startsWith("on")) element.addEventListener(key.slice(2), value);
    else if (key in element) element[key] = value;
    else element.setAttribute(key, value);
  }
  element.append(...children.filter(Boolean));
  return element;
}

// Redraws a region and puts the keyboard focus back on the control that had it.
function draw(container, ...children) {
  keepFocus(container, () => container.replaceChildren(...children.filter(Boolean)));
}

function keepFocus(container, change) {
  const name = (e) => e.dataset.key || e.ariaLabel || e.textContent;
  const had = document.activeElement;
  const active = container.contains(had) && had !== container ? name(had) : null;
  const caret = [had.selectionStart, had.selectionEnd]; // no numbers unless it holds text
  change();
  if (active === null || had.isConnected) return;
  const again = [...container.querySelectorAll("button, a, input, select, summary, textarea, h2[tabindex]")].find((e) => name(e) === active);
  (again ?? container).focus({ preventScroll: true });
  if (again && typeof caret[0] === "number") again.setSelectionRange(...caret);
}

async function api(path, body) {
  const options = body && { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) };
  const response = await fetch(path, options).catch(() => {
    throw new Error("The app is not running. Start it again with: reel-runbooks app");
  });
  const data = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(data.error || `The request failed (${response.status}).`);
  return data;
}

// Heard by screen readers, not seen.
function announce(text) {
  $("#heard").textContent = text;
}

// `undo` is true, or the name of another way back and what it runs.
function say(text, undo) {
  $("#message").replaceChildren(h("span", {}, text), ...(undo ? [h("button", { onclick: undo.run ?? undoLast }, icon(undo.symbol ?? "undo"), undo.name ?? "Undo")] : []));
  clearTimeout(say.timer);
  say.timer = setTimeout(() => $("#message").replaceChildren(), undo ? 10000 : 7000);
}
const fail = (error) => say(error.message);

// Every grouping edit goes through here and offers undo.
async function change(path, body, text) {
  try {
    const answer = await api(path, body);
    await load();
    say(text?.(answer) ?? `${state.totals.undo}.`, true);
    return answer;
  } catch (error) {
    fail(error);
    load();
  }
}

async function undoLast() {
  try {
    const { undone } = await api("/api/undo", {});
    await load();
    say(`Undone: ${undone}.`, { name: "Redo", symbol: "redo", run: redoLast });
    loadAi();
  } catch (error) {
    fail(error);
  }
}

async function redoLast() {
  try {
    const { redone } = await api("/api/redo", {});
    await load();
    say(`Redone: ${redone}.`, true);
    loadAi();
  } catch (error) {
    fail(error);
  }
}

let loading = 0;
async function load() {
  const mine = ++loading;
  try {
    const query = new URLSearchParams({ q: state.text, type: state.kind, group: state.group });
    const list = unmade() ? `/api/unmade?which=${state.group}&` : `/api/${state.section}?`;
    // A conversation shows which posts are in their proposed folders, and an undo changes that too.
    const talk = state.asking && state.talk?.id;
    const [posts, groups, asked] = await Promise.all([api(`${list}${query}`), api(`/api/groups?section=${state.section}`), talk && api(`/api/asked/${talk}`)]);
    if (mine !== loading) return; // a newer search has started
    if (asked && state.talk?.id === talk) state.talk = asked;
    state.all = posts;
    state.posts = showsRunbooks() ? filtered(posts) : posts;
    state.groups = groups.groups;
    state.here = inside(Number(state.group));
    state.totals = groups;
  } catch (error) {
    return fail(error);
  }
  // Never act on posts the owner can no longer see.
  const visible = new Set(state.posts.map((p) => p.id));
  state.selected = new Set([...state.selected].filter((id) => visible.has(id)));
  render();
  if (state.review) refreshReview();
  if (state.activity) loadActivity();
  await loadPanel();
}

const places = {};

// Each section comes back as it was left: its folder, search, filters, order and open item.
function openSection(name, then = {}) {
  if (name !== state.section) {
    places[state.section] = { ...Object.fromEntries(Object.keys(START).map((key) => [key, state[key]])), view: state.view };
    const view = localStorage.getItem(name === "runbooks" ? "view-runbooks" : "view") ?? (name === "runbooks" ? "list" : "grid");
    Object.assign(state, START, { view }, places[name], { section: name, all: [], posts: [], groups: [], totals: {}, detail: null, renaming: null, last: null });
    state.selected.clear();
    localStorage.setItem("section", name);
    $("main").scrollTop = 0;
  }
  if (then.open) reset(then.open);
  Object.assign(state, then, { reading: false, review: false, asking: false, activity: null });
  $("#search").value = state.text;
  return load();
}

const groupName = (id) => state.groups.find((g) => g.id === id)?.name ?? "";
const childrenOf = (id) => state.groups.filter((g) => g.parent === id);
// The folder and every folder in it.
const inside = (id) => new Set([id, ...childrenOf(id).flatMap((g) => [...inside(g.id)])]);
const currentGroup = () => state.groups.find((g) => String(g.id) === state.group);
const plural = (n, word) => `${n.toLocaleString()} ${word}${n === 1 ? "" : "s"}`;
const day = (seconds) => new Date(seconds * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
const savedOn = (post) => (post.saved_exact ? "" : "about ") + day(post.saved_at);
const length = (seconds) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
const by = (post) => (post.creator ? `@${post.creator}` : "Unknown creator");
const KINDS = { video: ["Video", "play_circle"], photo: ["Photo", "image"], carousel: ["Carousel", "view_carousel"] };

// A post has no title of its own: the first sentence of the caption stands in.
function firstSentence(caption) {
  return caption.replace(/#[^\s#]+/g, "").trim().split(/\n|(?<=[.!?])\s/)[0].trim();
}
const titleOf = (post) => post.title || firstSentence(post.caption).replace(/(?<!\.)\.$/, "") || post.caption || "No caption";
const shownGroup = (post) => groupName(post.groups.find((g) => state.here.has(g)) ?? post.groups[0]);

function sorted() {
  const [key, direction] = sortNow().split(":");
  const posts = [...state.posts]; // the server sends newest or best match first
  if (key === "match") return posts;
  if (key !== "saved") {
    const value = { title: titleOf, creator: (p) => p.creator, kind: (p) => p.kind, group: shownGroup }[key];
    const compare = new Intl.Collator().compare;
    const keyed = posts.map((p) => [value(p), p]).sort((a, b) => compare(a[0], b[0]));
    posts.splice(0, posts.length, ...keyed.map(([, p]) => p));
  }
  return direction === (key === "saved" ? "asc" : "desc") ? posts.reverse() : posts;
}

/* Posts */

function picture(post, badge) {
  const [name, symbol] = KINDS[post.kind];
  return h("div", { className: "frame" }, post.has_picture
    ? h("img", { className: "picture", src: `/picture/${post.shortcode}`, alt: "", loading: "lazy", draggable: false })
    : h("div", { className: "picture" }, icon(symbol), `${name}, no picture`),
  badge && h("span", { className: "badge" }, badge));
}

function select(id, range) {
  const ids = sorted().map((p) => p.id);
  const from = ids.indexOf(state.last);
  const to = ids.indexOf(id);
  const on = !state.selected.has(id);
  const span = range && from >= 0 ? ids.slice(Math.min(from, to), Math.max(from, to) + 1) : [id];
  for (const each of span) on ? state.selected.add(each) : state.selected.delete(each);
  state.last = id;
  mark();
}

// Redrawing thousands of posts on each tick is slow, so only the marks change.
function mark() {
  for (const article of document.querySelectorAll("article")) {
    const id = Number(article.dataset.id);
    article.classList.toggle("selected", state.selected.has(id));
    article.classList.toggle("open", state.open === id);
    article.querySelector(".check").ariaChecked = String(state.selected.has(id));
  }
  $("main").classList.toggle("picking", state.selected.size > 0);
  const all = $(".head .check");
  if (all) {
    all.checked = state.selected.size === state.posts.length;
    all.indeterminate = state.selected.size > 0 && !all.checked;
  }
  drawBar();
}

function reset(id) {
  Object.assign(state, { open: id, draft: "", shown: null, tab: 0, version: null });
  state.expanded.clear();
}

function open(id) {
  if (state.open !== id) reset(id);
  mark();
  return loadPanel();
}

function item(post, className, ...content) {
  return h("article", {
    className,
    "data-id": post.id,
    draggable: !unmade(),
    onclick: () => open(post.id),
    ondblclick: (e) => { if (showsRunbooks() && !e.target.matches(".check")) read(post.id); },
    ondragstart: (e) => {
      const ids = state.selected.has(post.id) ? [...state.selected] : [post.id];
      e.dataTransfer.setData("text/plain", JSON.stringify(ids));
      e.dataTransfer.effectAllowed = "move"; // no plus sign at the pointer
    },
    // Not an input: browsers and password managers go through all form fields, which took seconds with one on each of 2,000 posts.
  }, h("button", {
    role: "checkbox", ariaChecked: "false", className: "check", ariaLabel: `Select ${titleOf(post)}`, "data-key": `check ${post.id}`,
    onclick: (e) => { e.stopPropagation(); select(post.id, e.shiftKey); },
  }), ...content);
}

const titleButton = (post) => h("button", { className: "title", "data-key": `open ${post.id}` }, titleOf(post));
const tag = (text) => (text ? h("span", { className: "tag", title: text }, text) : h("span"));

function card(post) {
  const badge = showsRunbooks() ? words(post.type) : post.duration ? length(post.duration) : post.kind === "photo" ? "" : KINDS[post.kind][0];
  return item(post, "card", picture(post, badge),
    h("div", { className: "text" },
      h("div", { className: "meta" }, h("span", { className: "creator" }, by(post)), tag(shownGroup(post))),
      titleButton(post)));
}

function row(post) {
  const article = item(post, "row", picture(post),
    h("div", { className: "name" }, titleButton(post)),
    h("div", { className: "creator" }, by(post)),
    tag(KINDS[post.kind][0]),
    tag(shownGroup(post) || "Unsorted"),
    h("div", { className: "date" }, savedOn(post)));
  article.role = "row";
  for (const cell of article.children) if (!cell.matches(".check")) cell.role = "cell";
  return article;
}

function head() {
  const [key, direction] = state.sort.split(":");
  const column = (name, own) => {
    const active = key === own;
    const next = active ? (direction === "asc" ? "desc" : "asc") : own === "saved" ? "desc" : "asc";
    const symbol = active ? icon("arrow_upward", direction === "asc" ? "" : "flip") : icon("unfold_more");
    return h("div", { role: "columnheader", ...(active && { ariaSort: direction === "asc" ? "ascending" : "descending" }) },
      h("button", { "data-key": `sort ${own}`, onclick: () => sortBy(`${own}:${next}`) }, name, symbol));
  };
  return h("div", { className: "head", role: "row" },
    h("input", {
      type: "checkbox", className: "check", ariaLabel: "Select all posts shown",
      onclick: () => {
        state.selected = new Set(state.selected.size === state.posts.length ? [] : state.posts.map((p) => p.id));
        mark();
      },
    }),
    h("span"), column("Caption", "title"), column("Creator", "creator"), column("Type", "kind"), column("Folder", "group"), column("Date saved", "saved"));
}

function heading() {
  const group = currentGroup();
  if (!group) return null;
  const above = [];
  for (let g = group; (g = state.groups.find((x) => x.id === g.parent)); ) above.unshift(g);
  return h("div", { className: "heading" },
    h("h2", {}, ...above.flatMap((g) => [h("button", { className: "crumb", onclick: () => openGroup(String(g.id)) }, g.name), " / "]),
      group.name, h("span", { className: "muted" }, plural(group.count, noun()))),
    h("button", { onclick: () => rename(group.id) }, icon("edit"), "Rename"),
    moveInto(group),
    mergeInto(group),
    h("button", { className: "danger", onclick: () => deleteFolder(group) }, icon("delete"), "Delete folder"));
}

function empty() {
  if (unmade() && !state.text) return h("div", { className: "empty" }, icon("check"), h("p", {}, UNMADE[state.group][3]));
  if (!state.totals.total && runbooks()) {
    return h("div", { className: "empty" }, icon("menu_book"), h("p", {}, "No runbooks yet. They are made from the saved videos in Waiting."),
      h("button", { className: "soft", onclick: () => makeRunbooks() }, "Make runbooks"));
  }
  if (!state.totals.total) {
    return h("div", { className: "empty" }, icon("bookmarks"), h("p", {}, "No posts yet. In a terminal, run: reel-runbooks import <export-folder>"));
  }
  const narrowed = state.text || state.kind || state.type || state.tag || state.date;
  return h("div", { className: "empty" }, icon(narrowed ? "search" : "inbox"),
    h("p", {}, narrowed ? `No ${unmade() ? "video" : noun()}s match.` : state.group === "unsorted" ? "Everything is in a folder." : `This folder is empty. Drag ${noun()}s or folders onto its name to add them.`),
    narrowed && h("button", {
      className: "soft",
      onclick: () => { state.text = state.kind = state.type = state.tag = state.date = $("#search").value = ""; load(); },
    }, "Clear search and filters"));
}

/* Header, folders and selection bar */

// Looks like a button, works like a select. `options` holds [value, name] pairs or whole elements.
function choose(label, symbol, options, pick, after) {
  return h("span", { className: "choose" }, symbol && icon(symbol), label, after && icon(after),
    h("select", { ariaLabel: label, onchange: (e) => pick(e.target.value) },
      h("option", { value: "", hidden: true }, label), ...options.map((o) => (Array.isArray(o) ? h("option", { value: o[0] }, o[1]) : o))));
}
const others = (except) => state.groups.filter((g) => !except.includes(g.id)).map((g) => [String(g.id), g.path]);

// Also offers a new folder, so nobody has to leave the post to make one.
function chooseGroup(label, symbol, except, pick) {
  return choose(label, symbol, [...others(except), ["new", "New folder..."]], async (value) => {
    if (value !== "new") return pick(Number(value));
    const id = await newGroup();
    if (id) pick(id);
    else render();
  });
}

function openGroup(key) {
  if (state.group === key && !state.reading && !state.review && !state.asking && !state.activity) return;
  state.group = key;
  state.reading = state.review = state.asking = false;
  state.activity = null;
  $("main").scrollTop = 0;
  load();
}

function navButton(key, name, symbol, count) {
  return h("button", { className: "open", "data-key": `group ${key}`, title: name, onclick: () => openGroup(key) },
    icon(symbol, "face"), h("span", { className: "name" }, name), h("span", { className: "count" }, String(count)));
}

async function newGroup(parent = null) {
  const name = await askName(parent ? `New folder in ${groupName(parent)}` : "New folder", "", "Create");
  return name && (await folderChange({ action: "create", name, parent, section: state.section }))?.id;
}

function place(posts, group, only = false) {
  return change("/api/place", { posts, add: [group], only }, () => `${only ? "Moved" : "Added"} ${plural(posts.length, noun())} to ${groupName(group)}.`);
}

/* Folder tree */

const folderChange = (body, text) => change("/api/groups", body, text && (() => text));

function moveFolder(group, into) {
  if (into) setClosed(into, false);
  return folderChange({ action: "move", id: group.id, into });
}

// Right above the folder `before`, or last.
function orderFolder(group, into, before = null) {
  if (into) setClosed(into, false);
  return folderChange({ action: "order", id: group.id, into, before });
}

// Among the folders beside it, one place up or down. Nothing at the end of the list.
function step(group, by) {
  const beside = childrenOf(group.parent);
  const at = beside.findIndex((g) => g.id === group.id) + by;
  if (at < 0 || at >= beside.length) return null;
  return () => orderFolder(group, group.parent, beside[by < 0 ? at : at + 1]?.id);
}

// The new folder's name is ready to edit, because "Code and Music" is only a first guess.
async function combine(group, onto) {
  const made = await folderChange({ action: "combine", id: group.id, onto: onto.id });
  if (made) rename(made.id);
}

function deleteFolder(group) {
  if (state.group === String(group.id)) state.group = "";
  const inner = childrenOf(group.id).length > 0;
  folderChange({ action: "delete", id: group.id }, `Deleted ${group.name}. Its ${noun()}s${inner ? " and the folders inside" : ""} are kept.`);
}

function moveInto(group) {
  const top = group.parent ? [["top", "Top level"]] : [];
  const targets = others([...inside(group.id), group.parent]);
  return choose("Move into", "drive_file_move", [...top, ...targets], (into) => moveFolder(group, into === "top" ? null : Number(into)));
}

function mergeInto(group) {
  return choose("Merge into", "call_merge", others([...inside(group.id)]), (into) => {
    if (state.group === String(group.id)) state.group = into;
    folderChange({ action: "merge", id: group.id, into: Number(into) });
  });
}

function setClosed(id, closed) {
  closed ? state.closed.add(id) : state.closed.delete(id);
  localStorage.setItem("closed", JSON.stringify([...state.closed]));
  // Not a redraw: that would end a drag that is under way.
  const row = document.querySelector(`.folder[data-id="${id}"]`);
  row?.parentElement.classList.toggle("closed", closed);
  if (row) row.querySelector(".twist").ariaExpanded = String(!closed);
}

function folderItem(group) {
  const children = childrenOf(group.id);
  const renaming = state.renaming?.id === group.id;
  const row = h("div", { className: "folder", "data-id": group.id, draggable: !renaming, style: `--digits: ${String(group.count).length}` },
    children.length ? h("button", {
      className: "twist", "data-key": `twist ${group.id}`, ariaLabel: `Folders in ${group.name}`, ariaExpanded: String(!state.closed.has(group.id)),
      onclick: () => setClosed(group.id, !state.closed.has(group.id)),
    }, icon("chevron_right")) : h("span", { className: "twist" }),
    renaming ? h("span", { className: "open" }, icon(groupIcon(group), "face"), renameField(group))
    : navButton(String(group.id), group.name, groupIcon(group), group.count),
    !renaming && h("button", {
      className: "more", "data-key": `more ${group.id}`, ariaLabel: `Actions for ${group.name}`, title: "Folder actions", ariaHasPopup: "dialog",
      onclick: (e) => folderMenu(group, e.currentTarget),
    }, icon("more_horiz")));
  folderDrag(row, group);
  return h("li", { className: state.closed.has(group.id) ? "closed" : "" }, row, children.length > 0 && h("ul", {}, ...children.map(folderItem)));
}

let drawing = false;
let drawn = "";
function drawNav() {
  if (!state.groups.some((g) => g.id === state.renaming?.id)) state.renaming = null;
  // Opening a folder changes nothing here but the mark. Replacing its row would break a double-click in two.
  const now = JSON.stringify([state.section, state.groups, state.totals, state.renaming?.id]);
  if (now !== drawn) drawTree();
  drawn = now;
  for (const b of document.querySelectorAll("nav button.open")) b.ariaCurrent = String(!state.asking && !state.activity && b.dataset.key === `group ${state.group}`);
}

function drawTree() {
  const title = h("h2", { className: "label" }, "Folders");
  dropZone(title, () => dragged?.parent && { text: "Move to the top level", run: () => moveFolder(dragged, null) });
  // Below the last folder, which can be open.
  const add = h("button", { className: "new", onclick: () => newGroup() }, icon("add"), "New folder");
  dropZone(add, () => dragged && childrenOf(null).at(-1).id !== dragged.id && { where: "above", text: "Move here, last at the top level", run: () => orderFolder(dragged, null) });
  drawing = true;
  draw($("#groups"), title,
    navButton("", `All ${noun()}s`, runbooks() ? "menu_book" : "inbox", state.totals.total ?? 0),
    navButton("unsorted", "Unsorted", "folder_open", state.totals.unsorted ?? 0),
    h("ul", {}, ...childrenOf(null).map(folderItem)),
    add);
  draw($("#unmade"), ...(runbooks() ? unmadeNav() : []));
  const { undo, redo } = state.totals;
  draw($("#undo"),
    undo && h("button", { title: `Undo: ${undo} (Cmd+Z)`, "data-key": "undo", onclick: undoLast }, icon("undo"), h("span", {}, `Undo: ${undo}`)),
    redo && h("button", { title: `Redo: ${redo} (Shift+Cmd+Z)`, "data-key": "redo", onclick: redoLast }, icon("redo"), h("span", {}, `Redo: ${redo}`)));
  drawUpdating();
  drawing = false;
}

function rename(id) {
  for (let g = state.groups.find((x) => x.id === id); (g = state.groups.find((x) => x.id === g.parent)); ) setClosed(g.id, false);
  state.renaming = { id, text: groupName(id) };
  drawNav();
  const input = $("#groups .rename");
  input?.focus();
  input?.select();
}

function renameField(group) {
  const finish = (save) => {
    if (state.renaming?.id !== group.id) return;
    const name = input.value.trim();
    state.renaming = null;
    drawNav();
    if (save && name && name !== group.name) folderChange({ action: "rename", id: group.id, name });
  };
  const input = h("input", {
    // The key of the button it stands in for, so that the focus goes back there.
    type: "text", className: "rename", "data-key": `group ${group.id}`, ariaLabel: `New name for ${group.name}`, value: state.renaming.text, maxLength: 60,
    oninput: () => { state.renaming.text = input.value; },
    onkeydown: (e) => {
      if (e.key !== "Enter" && e.key !== "Escape") return;
      e.preventDefault();
      finish(e.key === "Enter");
    },
    // Later, because redrawing between a press and its release would lose the click that took the focus away.
    onblur: () => { if (!drawing) setTimeout(() => { if (document.activeElement !== input) finish(true); }, 200); },
  });
  return input;
}

// A small box next to a control. The browser closes it on Esc or a click outside.
function popover(anchor, className, label, ...children) {
  $(".popover")?.remove();
  const box = h("div", { className: `popover ${className}`, popover: "auto", role: "dialog", ariaLabel: label }, ...children);
  box.addEventListener("toggle", (e) => { if (e.newState === "closed") box.remove(); });
  document.body.append(box);
  box.showPopover();
  const at = anchor.getBoundingClientRect();
  const below = at.bottom + 4 + box.offsetHeight <= innerHeight;
  box.style.top = `${Math.max(8, below ? at.bottom + 4 : at.top - 4 - box.offsetHeight)}px`;
  box.style.left = `${Math.min(at.left, innerWidth - box.offsetWidth - 8)}px`;
  (box.querySelector("[aria-pressed=true]") ?? box.querySelector("button")).focus();
  return box;
}

const rowOf = (id) => document.querySelector(`.folder[data-id="${id}"]`);

function folderMenu(group, anchor) {
  const item = (symbol, text, run, className = "") => h("button", { className, disabled: !run, onclick: () => { box.hidePopover(); run(); } }, icon(symbol), text);
  const list = (control) => { control.querySelector("select").addEventListener("change", () => box.hidePopover()); return control; };
  const box = popover(anchor, "menu", `Actions for ${group.name}`,
    item("edit", "Rename", () => rename(group.id)),
    item("palette", "Change icon", () => pickIcon(group)),
    item("create_new_folder", "New folder inside", () => newGroup(group.id)),
    item("auto_awesome", "Organize folder", state.ai.status.tidying ? null : () => organizeFolder(group)),
    item("arrow_upward", "Move up", step(group, -1)),
    item("arrow_downward", "Move down", step(group, 1)),
    list(moveInto(group)),
    list(choose("Combine with", "folder", others([...inside(group.id)]), (onto) => combine(group, state.groups.find((g) => g.id === Number(onto))))),
    list(mergeInto(group)),
    item("delete", "Delete folder", () => deleteFolder(group), "danger"));
}

function pickIcon(group) {
  const pick = (name) => { box.hidePopover(); folderChange({ action: "icon", id: group.id, icon: name }); };
  const now = groupIcon(group);
  const cells = PICKER.map((name) => h("button", { ariaLabel: name.replaceAll("_", " "), title: name.replaceAll("_", " "), ariaPressed: String(name === now), onclick: () => pick(name) }, icon(name)));
  const box = popover(rowOf(group.id).querySelector(".face"), "icons", `Icon for ${group.name}`,
    ...cells, group.icon && h("button", { className: "auto", onclick: () => pick(null) }, "Choose from the name"));
  box.addEventListener("keydown", (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 6, ArrowUp: -6 }[e.key];
    if (!step) return;
    e.preventDefault();
    cells[cells.indexOf(document.activeElement) + step]?.focus();
  });
}

/* Dragging folders, and posts onto folders */

let dragged = null;

// What a drop here would do. The target says it before the drop. The upper and lower quarter of a row are the places
// above and below it, the rest is the folder itself.
function dropRule(target, e) {
  const [from, onto] = [dragged, target];
  if (from.id === onto.id) return null;
  const within = inside(from.id).has(onto.id) && { text: "A folder cannot go inside itself" };
  const box = e.currentTarget.getBoundingClientRect();
  const height = (e.clientY - box.top) / box.height;
  if (height < 0.25 || height > 0.75) {
    const others = (id) => childrenOf(id).filter((g) => g.id !== from.id);
    const open = height > 0.75 && !state.closed.has(onto.id) && others(onto.id);
    const beside = others(onto.parent);
    // Below an open folder is the first place inside it.
    const [into, before] = height < 0.25 ? [onto.parent, onto.id]
      : open?.length ? [onto.id, open[0].id] : [onto.parent, beside[beside.findIndex((g) => g.id === onto.id) + 1]?.id ?? null];
    const now = childrenOf(from.parent);
    const next = now[now.findIndex((g) => g.id === from.id) + 1]?.id ?? null;
    if (from.parent === into && next === before) return null; // where it is already
    const where = height < 0.25 ? "above" : "below";
    return within || { where, text: into === from.parent ? "Move here" : into ? `Move here, inside ${groupName(into)}` : "Move here, to the top level", run: () => orderFolder(from, into, before) };
  }
  if (within) return within;
  if (from.parent === onto.id) return { text: `Already in ${onto.name}` };
  if (childrenOf(onto.id).length || !onto.count) return { text: "Move inside", run: () => moveFolder(from, onto.id) };
  return { text: "Combine into a new folder", run: () => combine(from, onto) };
}

// `rule` gives nothing for a drag that this element does not take, and no `run` for a drop that it refuses.
function dropZone(element, rule) {
  let shown = null;
  const clear = () => {
    clearTimeout(element.timer);
    element.classList.remove("drop", "refuse", "above", "below");
    element.querySelector(".hint")?.remove();
    shown = null;
  };
  const over = (e) => {
    const drop = rule(e);
    if (!drop) return clear();
    e.preventDefault();
    const now = `${drop.where} ${drop.text}`;
    if (shown === now) return;
    clear();
    shown = now;
    element.classList.add(drop.run && drop.where ? drop.where : "drop");
    element.classList.toggle("refuse", !drop.run);
    element.append(h("span", { className: "hint" }, drop.text));
    // Resting on a closed folder opens it.
    const id = Number(element.dataset.id);
    if (!drop.where && state.closed.has(id)) element.timer = setTimeout(() => setClosed(id, false), 700);
  };
  // Both, or a drop right after entering is lost.
  element.addEventListener("dragenter", over);
  element.addEventListener("dragover", over);
  element.addEventListener("dragleave", (e) => { if (!element.contains(e.relatedTarget)) clear(); });
  element.addEventListener("drop", (e) => {
    const drop = rule(e);
    clear();
    if (!drop) return;
    e.preventDefault();
    drop.run ? drop.run(e.dataTransfer) : say(`${drop.text}.`);
  });
}

function folderDrag(row, group) {
  row.addEventListener("dragstart", (e) => {
    dragged = group;
    e.dataTransfer.setData("application/x-folder", String(group.id));
    e.dataTransfer.effectAllowed = "move";
    row.classList.add("dragging");
  });
  row.addEventListener("dragend", () => {
    dragged = null;
    row.classList.remove("dragging");
  });
  // Posts move, like "Move to folder" in the bar. "Add to folder" there keeps them in the old one too.
  dropZone(row, (e) => (dragged ? dropRule(group, e) : { text: "Move to this folder", run: (data) => {
    const posts = data.getData("text/plain");
    if (/^\[[\d,]+\]$/.test(posts)) place(JSON.parse(posts), group.id, true);
  } }));
}

function drawBar() {
  const bar = $("#bar");
  bar.hidden = state.selected.size === 0;
  if (bar.hidden) return;
  const posts = [...state.selected];
  const clear = () => h("button", { className: "primary count", "data-key": "clear", ariaLabel: `${posts.length} selected. Clear selection`, title: "Clear selection (Esc)", onclick: clearSelection },
    `${posts.length} selected`, icon("close"));
  const here = currentGroup();
  const grouped = state.group !== "unsorted";
  const from = here ? here.name : "all folders";
  const make = (name, className) => h("button", { className, onclick: () => makeRunbooks(posts) }, icon("menu_book"), name);
  const prompt = h("button", { className: "primary run", onclick: () => promptMany(posts) }, icon("auto_awesome"), "Run AI prompt");
  if (unmade()) return draw(bar, clear(), state.group === "skipped" ? prompt : make(state.group === "waiting" ? "Make runbooks" : "Try again", "primary run"));
  draw(bar, clear(),
    chooseGroup("Move to folder", "drive_file_move", [], (id) => place(posts, id, true)),
    chooseGroup("Add to folder", "create_new_folder", [], (id) => place(posts, id)),
    grouped && h("button", {
      className: "danger", title: `Take out of ${from}. The ${noun()}s stay in your library.`,
      onclick: () => change("/api/place", { posts, remove: here ? [...state.here] : state.groups.map((g) => g.id) }, () => `Removed ${plural(posts.length, noun())} from ${from}.`),
    }, icon("delete"), "Remove"),
    !runbooks() && make("Make runbooks", ""),
    !runbooks() && prompt);
}

function clearSelection() {
  state.selected.clear();
  mark();
}

function sortBy(sort) {
  state.best = sort === "match";
  if (!state.best) state.sort = sort;
  render();
}

function render() {
  drawNav();
  const names = sortNames();
  draw($("#sort"), choose(names[sortNow()], "sort", Object.entries(names), sortBy, "expand_more"));
  $("#sort select").ariaLabel = `Sort. Now ${names[sortNow()]}`;
  $("#search").placeholder = `Search ${((unmade() ? state.totals.unmade?.[state.group] : state.totals.total) ?? 0).toLocaleString()} ${unmade() ? "video" : noun()}s...`;
  $("#search").ariaLabel = showsRunbooks() ? "Search titles, steps, tags and creators" : "Search captions, creators and hashtags";
  const full = Boolean(state.reading || state.review || state.asking || state.activity);
  $("#kinds").hidden = runbooks() || state.review || state.asking || Boolean(state.activity);
  $("#activity").ariaPressed = String(Boolean(state.activity));
  drawSuggestions();
  $("#filters").hidden = !showsRunbooks() || full;
  $("#make").hidden = !runbooks() || full;
  $("#sort").hidden = $("#view").hidden = full;
  if (showsRunbooks()) drawFilters();
  for (const b of document.querySelectorAll("[data-section]")) b.ariaPressed = String(b.dataset.section === state.section);
  for (const b of document.querySelectorAll("[data-view]")) b.ariaPressed = String(b.dataset.view === state.view);
  for (const b of document.querySelectorAll("[data-kind]")) b.ariaPressed = String(b.dataset.kind === state.kind);
  if (state.review) drawReview();
  else if (state.asking) drawAsk();
  else if (state.activity) drawActivity();
  else if (!state.reading) drawList(); // the full view is drawn with its panel
  mark();
}

function drawList() {
  const posts = sorted();
  draw($("main"), unmade() ? unmadeHeading() : heading(), !posts.length ? empty()
    : state.view === "grid" ? h("div", { className: "grid" }, ...posts.map(card))
    : runbooks() ? h("div", { className: "runbooks" }, ...posts.map(unmade() ? reelRow : runbookRow))
    : h("div", { className: "list", role: "table", ariaLabel: "Posts" }, head(), ...posts.map(row)));
  getReady();
}

/* Detail panel */

async function loadPanel() {
  const { open: id, section } = state;
  const isRunbook = showsRunbooks();
  let detail = null;
  try {
    detail = id && (await api(`/api/${isRunbook ? "runbook" : "post"}/${id}`));
  } catch (error) {
    fail(error);
  }
  if (id !== state.open || section !== state.section || isRunbook !== showsRunbooks()) return; // something else was opened meanwhile
  const other = state.detail?.post.id !== detail?.post.id;
  // A fuller version that has just been written is shown at once.
  if (isRunbook && !other && detail && detail.results.length > state.detail.results.length) Object.assign(state, { version: detail.results[0].id, tab: 0 });
  state.detail = detail && { ...detail, related: other ? [] : state.detail.related };
  drawPanel();
  if (other) $("aside").scrollTop = 0;
  if (detail) loadRelated(state.detail);
}

// Comes after the panel, because finding related items takes longer than showing the post.
async function loadRelated(detail) {
  try {
    const related = await api(`/api/related/${detail.post.id}`);
    if (state.detail !== detail || JSON.stringify(related) === JSON.stringify(detail.related)) return;
    detail.related = related;
    if (!state.reading) drawPanel();
  } catch (error) {
    fail(error);
  }
}

const listed = new Intl.ListFormat("en-GB");
const connection = ({ words, same_creator, folder }) => [`Both mention ${listed.format(words)}`, same_creator && "Same creator", folder && `Both in ${folder}`].filter(Boolean).join(". ");

// In Runbooks a post without a runbook opens in Posts.
async function openRelated({ id, title }) {
  if (runbooks() && !title) return showPost(id);
  await open(id);
  $("aside h2")?.focus({ preventScroll: true });
}

function relatedSection(related) {
  return related.length > 0 && h("section", {},
    h("h3", { className: "label" }, "Related"),
    h("div", { className: "related" }, ...related.map((found) => sourceCard(found, connection(found), () => openRelated(found)))));
}

function closePanel() {
  const id = state.open;
  state.open = state.detail = null;
  state.reading = false;
  drawPanel();
  mark();
  if (state.asking) markSource();
  document.querySelector(`article[data-id="${id}"] .title, .source[data-id="${id}"]`)?.focus({ preventScroll: true });
}

function drawPanel() {
  const aside = $("aside");
  aside.hidden = !state.detail;
  if (!state.detail) return aside.replaceChildren();
  if (state.detail.text) return state.reading ? drawReading() : drawRunbookPanel();
  const { post, comments, results, runbook, reel_status, activity, related } = state.detail;
  drawAround(aside, post,
    panelHead(post, closePanel),
    captionSection(post),
    runbookSection(post, runbook, reel_status),
    !runbooks() && foldersSection(post),
    promptSection(post, results),
    relatedSection(related),
    commentsSection(comments),
    historySection(activity));
}

function openRunbook(id) {
  openSection("runbooks", { open: id, group: "" });
  read(id, "posts");
}

function panelHead(post, close) {
  const instagram = post.url.startsWith("https://www.instagram.com/");
  return h("div", { className: "panel-head" }, h("span", {}, by(post)),
    instagram && h("a", { href: post.url, target: "_blank", rel: "noreferrer", ariaLabel: "Open on Instagram", title: "Open on Instagram" }, icon("open_in_new")),
    h("button", { className: "icon", ariaLabel: "Close", title: state.reading ? "Close" : "Close (Esc)", onclick: close }, icon("close")));
}

function captionSection(post) {
  const tags = post.hashtags.split(" ").filter(Boolean).map((t) => `#${t}`).join(" ");
  const body = post.caption.replace(/(\s*#[^\s#]+)+\s*$/, "").trim();
  const title = firstSentence(post.caption);
  const rest = title && body.startsWith(title) ? body.slice(title.length).trim() : body;
  return h("section", {},
    h("h2", { tabIndex: -1, "data-key": "heading" }, titleOf(post)),
    rest && h("p", { className: "caption" }, rest),
    tags && h("p", { className: "tags" }, tags),
    h("p", { className: "saved" }, `Saved ${savedOn(post)}`));
}

function foldersSection(post) {
  return h("section", {},
    h("h3", { className: "label" }, "Folders"),
    h("div", { className: "chips" },
      ...post.groups.map((g) => h("span", { className: "chip", title: state.groups.find((x) => x.id === g)?.path }, groupName(g), h("button", {
        ariaLabel: `Remove from ${groupName(g)}`,
        onclick: () => change("/api/place", { posts: [post.id], remove: [g] }, () => `Removed from ${groupName(g)}.`),
      }, icon("close")))),
      chooseGroup("+ Add", null, post.groups, (g) => place([post.id], g))));
}

function commentsSection(comments) {
  return h("section", {},
    h("h3", { className: "label" }, `Comments (${comments.length})`),
    ...(comments.length
      ? comments.map((c) => h("p", { className: "comment" }, h("strong", {}, c.username), ` ${c.text}`))
      : [h("p", { className: "comment" }, "None in the import.")]));
}

function promptSection(post, results) {
  const { status, presets } = state.ai;
  const running = status.prompts.filter(([id]) => id === post.id).map(([, label]) => label);
  const shown = results.find((r) => r.id === state.shown) ?? results[0];
  const run = (preset, text = "") => ask([post.id], preset, text);
  const input = h("input", {
    type: "text", placeholder: "Ask AI about this post...", ariaLabel: "Ask AI about this post", value: state.draft,
    oninput: (e) => { state.draft = e.target.value; },
  });
  return h("section", {},
    h("h3", { className: "label" }, icon("auto_awesome"), "Run AI prompt"),
    h("div", { className: "presets" }, ...presets.map((name) => h("button", {
      className: "soft", ariaPressed: String(shown?.label === name), disabled: running.includes(name),
      // A saved answer is shown again rather than paid for again.
      onclick: () => {
        const saved = results.find((r) => r.label === name);
        if (!saved) return run(name);
        state.shown = saved.id;
        drawPanel();
      },
    }, name))),
    h("form", {
      className: "ask",
      onsubmit: (e) => {
        e.preventDefault();
        if (!input.value.trim()) return input.focus();
        state.draft = "";
        run("", input.value);
      },
    }, input, h("button", { ariaLabel: "Send", title: "Send" }, icon("arrow_upward"))),
    status.errors[post.id] && h("p", { className: "error", role: "alert" }, status.errors[post.id]),
    ...running.map((label) => h("div", { className: "result running", role: "status" }, `${label === "Custom" ? "Your prompt" : label} is running...`,
      h("button", { onclick: stop }, "Stop"))),
    ...results.map((r) => resultCard(post, r, r === shown, run)));
}

// What Claude used for an answer. Older answers and requests that ended early have no numbers.
function usedText(used) {
  if (!used) return "Model and tokens were not reported.";
  const model = used.model.split(", ").map((name) => name.replace(/^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?$/, (_, family, major, minor) =>
    `${family[0].toUpperCase()}${family.slice(1)} ${[major, minor].filter(Boolean).join(".")}`)).join(", ");
  return `${model}, ${used.effort} effort. ${plural(used.input, "token")} in, ${used.output.toLocaleString()} out.`;
}
const usedLine = (used) => h("p", { className: "used", title: used ? `${plural(used.requests, "request")} to Claude. ${plural(used.cached, "token")} of the input came from its cache.` : "" }, usedText(used));

function resultCard(post, result, isOpen, run) {
  const [title, ...lines] = result.text.split("\n");
  return h("details", { className: "result", open: isOpen },
    h("summary", { "data-key": `result ${result.id}`, onclick: (e) => { e.preventDefault(); state.shown = result.id; drawPanel(); } },
      title.replace(/^#+\s*|\*\*/g, ""), h("span", {}, isOpen ? "Saved" : day(result.created_at))),
    result.label === "Custom" && h("p", { className: "comment" }, `You asked: ${result.prompt}`),
    h("div", { className: "answer" }, ...markdown(lines.join("\n"))),
    post.kind === "video" && !result.transcript && h("p", { className: "comment" }, "Made from the caption and comments. No video transcript was used."),
    usedLine(result.used),
    h("footer", {},
      h("button", { onclick: () => copy(result.text) }, "Copy"),
      h("button", { onclick: () => run(result.label === "Custom" ? "" : result.label, result.prompt) }, "Run again"),
      h("button", {
        onclick: () => deleteAnswer(result.id, "Delete this answer?", "This cannot be undone. The post stays."),
      }, "Delete")));
}

async function deleteAnswer(id, title, text) {
  if (!(await confirm(title, text, "Delete"))) return;
  await api(`/api/results/delete/${id}`, {}).catch(fail);
  loadPanel();
}

const copy = (text) => navigator.clipboard.writeText(text).then(() => say("Copied."), fail);

// `text` is a function, because the code of a block is still being read when its button is made.
function copyButton(text, name = "") {
  const button = h("button", {
    className: "copy", title: "Copy", ariaLabel: name ? `Copy ${name}` : "Copy code",
    onclick: async () => {
      await copy(text());
      button.firstChild.replaceWith(icon("check"));
      setTimeout(() => button.firstChild.replaceWith(icon("content_copy")), 1500);
    },
  }, icon("content_copy"), !name && "Copy");
  return button;
}

const outside = (url) => h("a", { href: url, target: "_blank", rel: "noreferrer" }, url);

// Just enough Markdown for the answers, built from text nodes. `rich` adds links, and copy buttons on code.
function markdown(text, rich = false) {
  const inline = (line) => line.split(/(\*\*[^*]+\*\*|`[^`]+`|https?:\/\/[^\s<>()\x60]*[^\s<>()\x60.,;:!?'"])/).filter(Boolean).flatMap((part) => {
    if (part.startsWith("**") && part.length > 4) return h("strong", {}, part.slice(2, -2));
    if (rich && /^https?:\/\/\S+$/.test(part)) return outside(part);
    if (!part.startsWith("`") || part.length < 3) return part;
    const code = part.slice(1, -1);
    // One word in code style is seldom something to paste.
    return rich && code.includes(" ") ? [h("code", {}, code), copyButton(() => code, code)] : h("code", {}, code);
  });
  const blocks = [];
  let code = null;
  for (const line of text.split("\n")) {
    if (line.trim().startsWith("```")) {
      if (code) code = null;
      else {
        const own = (code = h("code"));
        const block = h("pre", {}, own);
        // Without the last line break, which a terminal takes as Enter.
        blocks.push(rich ? h("div", { className: "code" }, block, copyButton(() => own.textContent.replace(/\n$/, ""))) : block);
      }
    } else if (code) {
      code.append(`${line}\n`);
    } else if (line.trim()) {
      const [, number, listed] = line.match(/^\s*(?:(\d+)[.)]|[-*\u2022])\s+(.*)/) ?? [];
      const title = line.match(/^#+\s+(.*)/);
      if (listed !== undefined) {
        const kind = number ? "OL" : "UL";
        if (blocks.at(-1)?.tagName !== kind) blocks.push(h(kind.toLowerCase(), number ? { start: Number(number) } : {}));
        blocks.at(-1).append(h("li", {}, ...inline(listed)));
      } else blocks.push(title ? h("h4", {}, ...inline(title[1])) : h("p", {}, ...inline(line)));
    }
  }
  return blocks;
}

/* AI */

// A plan that was just stopped is still being put away.
const busy = () => state.ai.status.organising || state.ai.status.tidying || state.ai.status.prompts.length > 0
  || Object.values(state.ai.plans).some((plan) => plan?.state === "planning");

async function loadAi() {
  clearTimeout(loadAi.timer);
  const before = state.ai;
  try {
    state.ai = await api("/api/ai");
  } catch (error) {
    return fail(error);
  }
  const { status, proposals } = state.ai;
  drawSuggestions();
  // Redraw the panel only when something about its post changed, so typing is not disturbed.
  const mine = (ai) => JSON.stringify([ai.status.prompts.filter(([id]) => id === state.open), ai.status.errors[state.open], ai.presets, ai.making.queue.indexOf(state.open), ai.making.queue[0] === state.open && ai.making.step,
    ai.making.failed[state.open], ai.making.made.includes(state.open)]);
  if (mine(before) !== mine(state.ai)) {
    if (state.open) await loadPanel();
  }
  if (before.status.prompts.length && !status.prompts.length) {
    const [id, label] = before.status.prompts.at(-1);
    say(status.errors[id] ? "The last AI prompt failed. Open its item to see why."
      : label === "Fuller runbook" ? "The fuller version is saved beside the original runbook." : "AI prompts finished. Answers are saved with each post.");
  }
  if (before.status.organising && !status.organising) {
    say(status.organise_message ?? `Claude suggests a folder for ${plural(proposals.length, "post")}. Nothing has moved yet.`);
    await load(); // some new posts are no longer new
  }
  followTidying(before, state.ai);
  await followAsking(before.asking, state.ai.asking);
  await followMaking(before.making, state.ai.making);
  await followUpdating(before.updating, state.ai.updating);
  if (busy() || asking().running || state.ai.making.queue.length || state.ai.updating.running) {
    clearTimeout(loadAi.timer);
    loadAi.timer = setTimeout(loadAi, 1200);
  }
}

async function ask(posts, preset, text) {
  try {
    await api("/api/prompt", { posts, preset, text });
    state.shown = null;
    await loadAi();
  } catch (error) {
    fail(error);
  }
}

async function stop() {
  await api("/api/stop", {}).catch(fail);
  state.ai.status = { prompts: [], organising: null, errors: {} };
  say("Stopped. Finished answers and suggestions are kept.");
  await loadAi();
  drawPanel();
}

/* Dialogs */

// `build` gets a function that closes the dialog with an answer. Esc and a click outside answer null.
function modal(className, build) {
  const dialog = $("dialog");
  let answer = null;
  const close = (value = null) => { answer = value; dialog.close(); };
  dialog.className = className;
  dialog.replaceChildren(...build(close).filter(Boolean));
  dialog.setAttribute("aria-labelledby", "dialog-title");
  // Braces matter: a handler that returns false cancels the click.
  dialog.onclick = (e) => { if (e.target === dialog) close(); };
  dialog.showModal();
  (dialog.querySelector("[data-first]") ?? dialog.querySelector("input[type=text], .presets button, .primary"))?.focus();
  return new Promise((resolve) => { dialog.onclose = () => { dialog.replaceChildren(); resolve(answer); }; });
}

const dialogHead = (title, text, close, symbol) => h("div", { className: "dialog-head" },
  h("div", {}, symbol && icon(symbol), h("h2", { id: "dialog-title" }, title),
    h("button", { type: "button", className: "icon", ariaLabel: "Close", onclick: () => close() }, icon("close"))),
  text && h("p", {}, text));
const dialogFoot = (...children) => h("div", { className: "dialog-foot" }, ...children);

function askName(title, value, action) {
  return modal("small", (close) => {
    const input = h("input", { type: "text", value, ariaLabel: "Folder name", placeholder: "Folder name", required: true, maxLength: 60 });
    return [dialogHead(title, "", close), h("form", { onsubmit: (e) => { e.preventDefault(); close(input.value.trim() || null); } },
      h("div", { className: "dialog-body" }, input),
      dialogFoot(h("button", { type: "button", className: "soft", onclick: () => close() }, "Cancel"), h("button", { className: "primary" }, action)))];
  });
}

function confirm(title, text, action) {
  return modal("small", (close) => [dialogHead(title, text, close),
    dialogFoot(h("button", { className: "soft", onclick: () => close() }, "Cancel"), h("button", { className: "primary", onclick: () => close(true) }, action))]);
}

async function promptMany(posts) {
  const answer = await modal("", (close) => {
    const input = h("input", { type: "text", placeholder: "Or write your own prompt...", ariaLabel: "Your own prompt" });
    return [dialogHead(`Run AI prompt on ${plural(posts.length, "post")}`, `Each post is one request to Claude, using your own Claude account. Answers are saved with the posts.`, close, "auto_awesome"),
      h("form", { onsubmit: (e) => { e.preventDefault(); if (input.value.trim()) close(["", input.value]); else input.focus(); } },
        h("div", { className: "dialog-body" },
          h("div", { className: "presets" }, ...state.ai.presets.map((name) => h("button", { type: "button", className: "soft", onclick: () => close([name, ""]) }, name))),
          input),
        dialogFoot(h("button", { type: "button", className: "soft", onclick: () => close() }, "Cancel"), h("button", { className: "primary" }, "Run my prompt")))];
  });
  if (answer) ask(posts, ...answer);
}

/* Start */

const LOOKS = { theme: ["light", "dark"], look: ["bordered", "plain"] };

function dress() {
  const { dataset } = document.documentElement;
  for (const [part, names] of Object.entries(LOOKS)) dataset[part] = names.includes(localStorage.getItem(part)) ? localStorage.getItem(part) : names[0];
  $("#theme").replaceChildren(icon(dataset.theme === "dark" ? "dark_mode" : "light_mode"));
}

function appearance() {
  const choice = (label, part) => [h("h3", { className: "label" }, label), h("div", { className: "sections", role: "group", ariaLabel: label },
    ...LOOKS[part].map((name) => h("button", {
      ariaPressed: String(document.documentElement.dataset[part] === name),
      onclick: () => { localStorage.setItem(part, name); dress(); draw(box, ...parts()); },
    }, name[0].toUpperCase() + name.slice(1))))];
  const parts = () => [...choice("Mode", "theme"), ...choice("Style", "look")];
  const box = popover($("#theme"), "looks", "Appearance", ...parts());
}

dress();
history.replaceState(null, "");
for (const element of document.querySelectorAll("[data-icon]")) element.prepend(icon(element.dataset.icon));
$("#theme").addEventListener("click", appearance);
$("#ask").addEventListener("click", () => openAsk());
$("#activity").addEventListener("click", () => (state.activity ? closeActivity() : openActivity()));
$("#organise").addEventListener("click", () => organise());
$("#make").addEventListener("click", () => makeRunbooks());
$("#groups").addEventListener("dblclick", (e) => {
  const group = state.groups.find((g) => String(g.id) === e.target.closest(".folder")?.dataset.id);
  if (!group || !e.target.closest("button.open")) return;
  e.target.closest(".face") ? pickIcon(group) : rename(group.id);
});
$("#groups").addEventListener("contextmenu", (e) => {
  const row = e.target.closest(".folder");
  if (!row || e.target.matches("input")) return;
  e.preventDefault();
  row.querySelector(".more").click();
});
$("nav").addEventListener("keydown", (e) => {
  if (!e.target.matches("button.open")) return;
  const id = Number(e.target.closest(".folder")?.dataset.id);
  const rows = [...document.querySelectorAll("nav button.open")].filter((b) => b.offsetParent);
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (step) rows[rows.indexOf(e.target) + step]?.focus();
  else if (id && e.key === "F2") rename(id);
  else if (id && childrenOf(id).length && (e.key === "ArrowLeft" || e.key === "ArrowRight")) setClosed(id, e.key === "ArrowLeft");
  else return;
  e.preventDefault();
});
$("#search").addEventListener("input", (e) => {
  if (!state.text.trim()) state.best = true;
  state.text = e.target.value;
  state.reading = state.review = state.asking = false;
  state.activity = null;
  clearTimeout(load.timer);
  load.timer = setTimeout(load, 150);
});
for (const button of document.querySelectorAll("[data-kind]")) {
  button.addEventListener("click", () => {
    state.kind = state.kind === button.dataset.kind ? "" : button.dataset.kind;
    load();
  });
}
for (const button of document.querySelectorAll("[data-view]")) {
  button.addEventListener("click", () => {
    state.view = button.dataset.view;
    localStorage.setItem(runbooks() ? "view-runbooks" : "view", state.view);
    render();
  });
}
for (const button of document.querySelectorAll("[data-section]")) {
  button.addEventListener("click", () => openSection(button.dataset.section));
}
$(".skip").addEventListener("click", (e) => { e.preventDefault(); $("main").focus(); });
// Only the full view adds steps to the browser's history.
addEventListener("popstate", (e) => {
  if (e.state?.ask) openAsk(e.state.ask.id, false, e.state.ask.from);
  else if (e.state?.activity) openActivity(false, e.state.activity);
  else if (state.asking) closeAsk();
  else if (state.activity) closeActivity();
  else if (state.reading) stopReading();
  else if (state.review) closeReview();
  else if (e.state?.review === state.section) openReview(false);
  else if (e.state?.reading && runbooks()) read(e.state.reading, e.state.from);
});
document.addEventListener("keydown", (e) => {
  // Esc closes the box or dialog in front, not what is behind it.
  if ($("dialog").open || $(".popover")) return;
  const typing = e.target.matches("input:not([type=checkbox]), textarea");
  if (e.key === "Escape" && !typing) state.reading || state.review || ((state.asking || state.activity) && !state.open) ? history.back() : state.open ? closePanel() : clearSelection();
  if (typing) return;
  if (e.key === "/") { e.preventDefault(); $("#search").focus(); }
  // With Shift the key is a capital letter.
  if (e.key.toLowerCase() === "z" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); e.shiftKey ? redoLast() : undoLast(); }
});
openSection(localStorage.getItem("section") === "runbooks" ? "runbooks" : "posts");
loadAi();
