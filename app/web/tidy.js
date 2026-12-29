// Tidies the folders: the dialog that starts it, the notes in the sidebar and the review. Uses the helpers of app.js.
"use strict";

const tidyPath = (part = "") => `/api/tidy?section=${state.section}&part=${part}`;
const tidy = (action, more = {}) => api("/api/tidy", { section: state.section, action, ...more });
const tidyStep = ({ section, done, total }) => (total ? `Sorting ${section}, ${done + 1} of ${total}` : "Planning the new folders");

/* Start */

// `first` names the choice that is ticked when the dialog opens.
async function organise(first) {
  let size, unsorted;
  try {
    [size, unsorted] = await Promise.all([api(tidyPath("size")), runbooks() ? [] : api("/api/posts?group=unsorted")]);
  } catch (error) {
    return fail(error);
  }
  const file = (name, posts) => ({
    name, count: plural(posts.length, "post"), empty: !posts.length,
    text: `Claude suggests a folder for each post, from the folders you have. At most ${plural(Math.ceil(posts.length / 40), "request")}, on your own Claude account.`,
    run: (note) => api("/api/organise", { posts, note }),
  });
  const choices = [{
    name: "Tidy all folders", count: plural(size.folders, "folder"), empty: !size.folders,
    text: `Claude plans a clearer tree for ${plural(size.folders, "folder")} with ${plural(size.posts, noun())}: broader folders, merged duplicates, no empty ones. At most ${plural(size.at_most, "request")}, on your own Claude account.${replaces()}`,
    run: (note) => startPlan(note),
  }];
  if (!runbooks()) {
    if (state.totals.new?.length) choices.push(file("Sort new posts", state.totals.new));
    if (state.selected.size) choices.push(file("File selected posts", [...state.selected]));
    choices.push(file("File unsorted posts", unsorted.map((p) => p.id)));
  }
  const chosen = choices.find((c) => c.name === first && !c.empty) ?? choices.find((c) => !c.empty);
  if (!chosen) return say("There are no folders to tidy yet.");
  return askPlan("Tidy folders", choices, chosen);
}

const replaces = () => (["ready", "failed"].includes(state.ai.plans[state.section]?.state) ? " This replaces the plan that is waiting." : "");

async function startPlan(note, within) {
  await tidy("start", { note, within });
  if (state.review) history.back(); // that plan is gone
}

// Plans what is inside one folder.
async function organizeFolder({ id, name }) {
  let size;
  try {
    size = await api(`${tidyPath("size")}&within=${id}`);
  } catch (error) {
    return fail(error);
  }
  if (!size.enough) return say(`${name} has too few ${noun()}s to make folders of.`);
  const inside = size.folders > 1 ? ` and the ${plural(size.folders - 1, "folder")} inside it` : "";
  return askPlan(`Organize ${name}`, [{
    text: `Claude plans folders inside ${name}, from its ${plural(size.posts, noun())}${inside}. ${name} keeps its name and place, and everything outside it stays as it is. At most ${plural(size.at_most, "request")}, on your own Claude account.${replaces()}`,
    run: (note) => startPlan(note, id),
  }]);
}

// Asks for a note and which of the choices to start. A single choice needs no asking.
async function askPlan(title, choices, chosen = choices[0]) {
  const single = choices.length === 1;
  const answer = await modal("", (close) => {
    const note = h("textarea", { rows: 2, placeholder: "Anything Claude should know? For example: keep surfing and sailing apart.", ariaLabel: "Note for Claude (optional)", ...(single && { "data-first": "" }) });
    const about = h("p", { className: "comment", role: "status" }, chosen.text);
    const options = single ? [] : choices.map((c) => h("label", { className: "option" },
      h("input", { type: "radio", name: "what", checked: c === chosen, disabled: c.empty, ...(c === chosen && { "data-first": "" }), onchange: () => { chosen = c; about.textContent = c.text; } }),
      c.name, h("span", {}, c.count)));
    return [dialogHead(title, "Nothing moves until you have seen it and applied it.", close, "auto_awesome"),
      h("form", { onsubmit: (e) => { e.preventDefault(); close(note.value); } },
        h("div", { className: "dialog-body", ...(!single && { role: "radiogroup", ariaLabel: "What to do" }) }, ...options, ...(single ? [about, note] : [note, about])),
        dialogFoot(state.ai.plans[state.section]?.state === "discarded" && h("button", { type: "button", className: "soft aside", onclick: () => { close(); restorePlan(); } }, "Bring back the last plan"),
          h("button", { type: "button", className: "soft", onclick: () => close() }, "Cancel"), h("button", { className: "primary" }, "Ask Claude")))];
  });
  if (answer === null) return;
  state.seen = null;
  await chosen.run(answer).catch(fail);
  loadAi();
}

/* Sidebar */

function drawSuggestions() {
  const { status, proposals, plans } = state.ai;
  const { organising, tidying, prompts } = status;
  const plan = plans?.[state.section];
  const note = (text, buttons, className = "") => h("div", { className }, h("p", { title: text }, text), h("div", {}, ...buttons));
  const button = (name, run) => h("button", { className: "soft", onclick: run }, name);
  // A plan for one folder is of no use without that folder.
  const planned = plan?.within && state.groups.find((g) => g.id === plan.within)?.name;
  const gone = Boolean(plan?.within && state.groups.length && !planned) && ["ready", "failed"].includes(plan.state);
  const running = tidying ? tidyStep(tidying) : organising ? `Filing posts, ${organising.done + 1} of ${organising.total || "..."}`
    : prompts.length > 0 && `${plural(prompts.length, "prompt")} left`;
  const fresh = state.totals.new?.length;
  draw($("#organise"), icon("auto_awesome"), "Tidy folders");
  $("#organise").disabled = Boolean(organising || tidying);
  draw($("#suggestions"),
    running && note(running, [h("span", { className: "spinner" }), button("Stop", stop)], "running"),
    !tidying && gone && note("The folder of the waiting plan no longer exists", [button("Discard", discardPlan)], "error"),
    !tidying && !gone && plan?.state === "ready" && note(planned ? `${planned} is ready to review` : "The new folders are ready", [button("Review", () => openReview())]),
    !tidying && !gone && plan?.state === "failed" && note(`The plan is not finished. ${plan.reason}`, [button("Continue", continuePlan), button("Discard", discardPlan)], "error"),
    !tidying && !gone && plan?.state === "failed" && plan.used && usedLine(plan.used),
    !runbooks() && !organising && status.organise_message && status.organise_message !== state.seen
      && note(status.organise_message, [button("Try again", () => organise("File unsorted posts")), button("Close", () => { state.seen = status.organise_message; drawSuggestions(); })], "error"),
    !runbooks() && !organising && proposals.length > 0 && note(`${plural(proposals.length, "post")} with a suggested folder`, [button("Review", review)]),
    !runbooks() && !organising && status.organise_used && proposals.length > 0 && usedLine(status.organise_used),
    !runbooks() && !organising && fresh > 0 && note(`${plural(fresh, "new post")} to sort`, [button("Sort", () => organise("Sort new posts"))]));
}

// Tells what changed since the last look. The review never opens by itself.
function followTidying(before, now) {
  // An answer can offer a plan, and says how far it is.
  if (state.asking && JSON.stringify([before.plans, before.status.tidying]) !== JSON.stringify([now.plans, now.status.tidying])) drawAsk();
  const step = now.status.tidying && tidyStep(now.status.tidying);
  if (step && step !== (before.status.tidying && tidyStep(before.status.tidying))) announce(step);
  if (!before.status.tidying || now.status.tidying) return;
  const plan = now.plans[before.status.tidying.section];
  const { section } = before.status.tidying;
  const where = section === state.section ? "The sidebar" : section === "runbooks" ? "The sidebar of Runbooks" : "The sidebar of Posts";
  const planned = section === state.section && plan?.within && groupName(plan.within);
  if (plan?.state === "ready") say(`${planned ? `The new folders in ${planned}` : "The new folders"} are ready. ${where} has the review. Nothing has moved yet.`);
  if (plan?.state === "failed") say(`The plan is not finished. ${where} says why.`);
}

async function continuePlan() {
  await tidy("continue").catch(fail);
  loadAi();
}

async function discardPlan() {
  try {
    await tidy("discard");
    if (state.review) history.back();
    say("Discarded the plan.", { name: "Bring back", run: restorePlan });
  } catch (error) {
    fail(error);
  }
  loadAi();
}

async function restorePlan() {
  await tidy("restore").then(() => say("The plan is back."), fail);
  loadAi();
}

/* Review of a plan: a tree as it is, a tree as it would be */

async function openReview(push = true) {
  try {
    state.plan = await api(tidyPath());
  } catch (error) {
    return fail(error);
  }
  if (state.plan.state !== "ready") return say("That plan is no longer waiting.");
  // A single folder starts open, because it is the only row.
  Object.assign(state, { review: true, reading: false, open: null, detail: null, unfolded: new Set(state.plan.within ? ["khere"] : []), twig: {}, naming: null });
  state.selected.clear();
  if (push) history.pushState({ review: state.section }, "");
  render();
  drawPanel();
  // The heading, so that an Enter meant for something else applies nothing.
  $("#review-title").focus();
}

async function closeReview() {
  state.review = false;
  $("main").focus();
  await load();
}

// After an import or another change of the folders while the review is open.
async function refreshReview() {
  try {
    const plan = await api(tidyPath());
    if (!state.review) return;
    if (plan.state !== "ready") return history.back();
    state.plan = plan;
    drawReview();
  } catch (error) {
    fail(error);
  }
}

let choosing = Promise.resolve();
// One after the other, because each builds on the choices that the last one left.
function decide(change, told) {
  choosing = choosing.then(async () => {
    const { folders, posts, names } = state.plan.choices;
    const kept = { folders: new Set(folders), posts: new Set(posts.map(String)), names: { ...names } };
    change(kept);
    const choices = { folders: [...kept.folders], posts: [...kept.posts].map((pair) => pair.split(",").map(Number)), names: kept.names };
    try {
      state.plan = await tidy("choose", { choices });
      announce(`${told} ${become()}.`);
    } catch (error) {
      fail(error);
    }
    if (state.review) drawReview();
  });
}

function become(past) {
  const { before, after, within } = state.plan;
  const verb = (one, then) => (past ? then : one);
  if (!within) return `${plural(before.length, "folder")} ${verb(before.length === 1 ? "becomes" : "become", "became")} ${after.length}`;
  // The folder itself stays, so only those inside it count.
  const [now, then] = [before.length - 1, after.length - 1];
  const { name } = before[0];
  if (!now) return `${name} ${verb("gets", "got")} ${plural(then, "folder")}`;
  return `${plural(now, "folder")} in ${name} ${verb(now === 1 ? "becomes" : "become", "became")} ${then}`;
}

async function applyPlan() {
  const text = become(true);
  try {
    await tidy("apply");
  } catch (error) {
    return fail(error);
  }
  say(`${text}.`, true);
  loadAi();
  history.back(); // closes the review, which loads the new folders
}

// What both trees are drawn from. Folders are places in `before` and `after`, and an id is always one of an existing folder.
function planShape() {
  const { before, after, homes, sorted, choices } = state.plan;
  const kept = new Set(choices.folders);
  const keptPosts = new Set(choices.posts.map(String));
  const childrenOf = (list) => {
    const inside = new Map();
    list.forEach((f, at) => inside.set(f.parent, [...(inside.get(f.parent) ?? []), at]));
    return (at) => inside.get(at) ?? [];
  };
  const path = (list, at) => (at === null ? "" : (list[at].parent === null ? "" : `${path(list, list[at].parent)} / `) + list[at].name);
  const was = new Map(before.map((f, at) => [f.id, at]));
  const sources = after.map(() => []);
  for (const [id, at] of Object.entries(homes)) sources[at].push(Number(id));
  // Posts that are sorted, or would be without the owner's choice.
  const posts = after.map(() => []);
  const sortedFrom = new Map();
  for (const s of sorted) {
    if (kept.has(s.folder)) continue;
    const stays = keptPosts.has(`${s.folder},${s.post}`);
    const planned = after.findIndex((f) => f.key === s.to);
    const joined = () => after.findIndex((f) => Object.hasOwn(f.posts, s.post) && f.from.includes(s.folder));
    const at = planned >= 0 ? planned : stays ? homes[s.folder] : joined();
    posts[at >= 0 ? at : homes[s.folder]].push({ ...s, stays });
    if (!stays) sortedFrom.set(s.folder, [...(sortedFrom.get(s.folder) ?? []), s]);
  }
  const parentId = (list, f) => (f.parent === null ? null : list[f.parent].id ?? "new");
  const changes = (id) => {
    const now = before[was.get(id)];
    const then = after[homes[id]];
    return !kept.has(id) && (then.id !== id || then.name !== now.name || parentId(before, now) !== parentId(after, then) || sortedFrom.has(id));
  };
  return { before, after, homes, kept, was, sources, posts, sortedFrom, changes, path, inside: childrenOf(after), insideNow: childrenOf(before), parentId };
}

const some = (names, most = 3) => names.slice(0, most).join(", ") + (names.length > most ? ` and ${names.length - most} more` : "");

function rowsNow(shape) {
  const { before, after, homes, changes, path, insideNow } = shape;
  const rows = [];
  const walk = (at, level) => {
    const f = before[at];
    const detail = changes(f.id) ? (after[homes[f.id]].id === f.id && after[homes[f.id]].name === f.name && f.parent === after[homes[f.id]].parent ? "split" : `goes to ${path(after, homes[f.id])}`) : "";
    rows.push({ key: `n${f.id}`, level, name: f.name, count: f.count, symbol: groupIcon(f), detail, ids: [f.id] });
    for (const child of insideNow(at)) walk(child, level + 1);
  };
  for (const at of insideNow(null)) walk(at, 1);
  return rows;
}

function rowsThen(shape) {
  const { before, after, kept, was, sources, posts, sortedFrom, changes, path, inside, parentId } = shape;
  const rows = [];
  const tick = (ids) => {
    const all = ids.filter((id) => kept.has(id) || changes(id));
    const on = all.filter((id) => !kept.has(id));
    return all.length > 0 && {
      checked: on.length === all.length ? "true" : on.length ? "mixed" : "false",
      toggle: (name) => decide((choices) => { for (const id of all) choices.folders[on.length === all.length ? "add" : "delete"](id); },
        on.length === all.length ? `${name} stays as it is.` : `${name} changes as planned.`),
    };
  };
  const below = (at) => [...sources[at], ...inside(at).flatMap(below)];
  const about = (at) => {
    const f = after[at];
    const own = sources[at];
    if (f.key === null) return own.some((id) => kept.has(id)) ? "stays as it is" : "";
    const words = [];
    const now = f.id === null ? null : before[was.get(f.id)];
    const others = own.filter((id) => id !== f.id).map((id) => before[was.get(id)].name);
    if (!now) words.push("new");
    else {
      if (now.name !== f.name) words.push(`was ${now.name}`);
      if (parentId(before, now) !== parentId(after, f)) words.push(f.parent === null ? "moved to the top level" : "moved in");
    }
    if (others.length) words.push(`with ${some(others)}`);
    const sorted = own.flatMap((id) => sortedFrom.get(id) ?? []);
    if (sorted.length) words.push(`split, ${plural(sorted.length, noun())} sorted`);
    const mine = sorted.filter((s) => s.by_owner).length;
    if (mine) words.push(`${mine} placed by you`);
    if (inside(at).length && !state.unfolded.has(`k${f.key}`)) words.push(`holds ${some(inside(at).map((child) => after[child].name))}`);
    return words.join(", ");
  };
  const walk = (at, level) => {
    const f = after[at];
    const key = f.key === null ? `f${f.id}` : `k${f.key}`;
    const merged = sources[at].filter((id) => kept.has(id) || changes(id));
    // With a single folder in it the row itself has the same tick.
    const listed = f.key !== null && below(at).length > 1 && (sources[at].length > 1 || inside(at).length > 0) ? merged : [];
    const open = inside(at).length || listed.length || posts[at].length ? state.unfolded.has(key) : null;
    rows.push({ key, level, name: f.name, count: f.count, symbol: groupIcon(f), detail: about(at), ids: below(at), open, plan: state.plan.within && f.key === "here" ? null : f.key, self: f.id, ...tick(below(at)) });
    if (!open) return;
    for (const child of inside(at)) walk(child, level + 1);
    for (const id of listed) {
      const now = before[was.get(id)];
      rows.push({ key: `s${id}`, level: level + 1, name: path(before, was.get(id)), count: Object.keys(now.posts).length, symbol: "call_merge", detail: id === f.id ? "the folder itself" : "goes in here", ids: [id], self: id, open: null, ...tick([id]) });
    }
    if (!posts[at].length) return;
    const on = posts[at].filter((p) => !p.stays);
    const all = on.length === posts[at].length;
    const group = `p${key}`;
    const set = (list, stay) => (choices) => { for (const p of list) choices.posts[stay ? "add" : "delete"](`${p.folder},${p.post}`); };
    rows.push({
      key: group, level: level + 1, name: `Sorted ${noun()}s`, count: posts[at].length, symbol: "sort", detail: "", ids: [...new Set(posts[at].map((p) => p.folder))],
      open: state.unfolded.has(group), checked: all ? "true" : on.length ? "mixed" : "false",
      toggle: () => decide(set(posts[at], all), all ? `These ${noun()}s stay where they are.` : `These ${noun()}s are sorted as planned.`),
    });
    if (!state.unfolded.has(group)) return;
    for (const p of posts[at]) {
      const from = before[was.get(p.folder)].name;
      rows.push({
        key: `${group} ${p.folder} ${p.post}`, level: level + 2, name: titleOf(p), detail: [p.stays ? `stays with ${from}` : `from ${from}`, p.by_owner && "placed by you"].filter(Boolean).join(", "),
        ids: [p.folder], open: null, checked: String(!p.stays), toggle: (name) => decide(set([p], !p.stays), `${name} ${p.stays ? "is sorted as planned" : `stays with ${from}`}.`),
      });
    }
  };
  for (const at of inside(null)) walk(at, 1);
  return rows;
}

function drawReview() {
  const { misses, before, after, within } = state.plan;
  const shape = planShape();
  const moving = [...shape.sortedFrom.values()].flat().length;
  const changed = [...shape.was.keys()].some(shape.changes);
  const top = after.filter((f) => f.parent === null).length;
  const folders = after.map((f) => `k${f.key}`);
  const allOpen = folders.every((key) => state.unfolded.has(key));
  const had = document.activeElement?.closest?.(".tree") && { side: document.activeElement.closest(".tree").dataset.side, at: [...document.activeElement.closest(".tree").children].indexOf(document.activeElement.closest(".twig")) };
  const scrolled = Object.fromEntries([...document.querySelectorAll(".tree")].map((t) => [t.dataset.side, t.scrollTop]));
  const now = tree("now", "Folders now", rowsNow(shape));
  const then = tree("then", "Folders after applying", rowsThen(shape));
  draw($("main"), h("div", { className: "review" },
    h("div", { className: "review-head" },
      h("h2", { id: "review-title", tabIndex: -1 }, within ? `Review ${before[0].name}` : "Review the new folders"),
      h("p", {}, `${become()}${within ? "" : `, ${top} of them at the top level`}.${moving ? ` ${plural(moving, noun())} ${moving === 1 ? "is" : "are"} sorted one by one.` : ""} Untick what should stay as it is. You can undo it afterwards.`),
      usedLine(state.ai.plans[state.section]?.used),
      misses.length > 0 && h("details", { className: "more-text" }, h("summary", {}, `${plural(misses.length, "thing")} to look at`, icon("expand_more")), h("ul", {}, ...misses.map((text) => h("li", {}, text))))),
    h("div", { className: "trees" },
      h("section", { className: "now" }, h("h3", { className: "label" }, "Now"), now),
      h("section", {}, h("h3", { className: "label" }, "After",
        h("button", { onclick: () => { state.unfolded = new Set(allOpen ? [] : folders); drawReview(); } }, allOpen ? "Close all" : "Open all")), then)),
    h("div", { className: "review-foot" },
      h("button", { className: "soft", onclick: () => history.back() }, "Decide later"),
      h("button", { className: "soft", onclick: discardPlan }, "Discard"),
      h("button", { className: "primary", disabled: !changed, onclick: applyPlan }, changed ? `Apply: ${become()}` : "Nothing to apply"))));
  for (const t of [now, then]) t.scrollTop = scrolled[t.dataset.side] ?? 0;
  if (state.naming) {
    const field = then.querySelector("input[type=text]");
    field?.focus();
    field?.select();
  } else if (had) {
    const t = had.side === "now" ? now : then;
    // The row itself if it is still there, else the one that took its place.
    (t.querySelector('[tabindex="0"]') ?? t.lastElementChild)?.focus({ preventScroll: true });
  }
}

// One tab stop. The arrow keys move inside it.
function tree(side, label, rows) {
  const { [side]: key, [`${side} self`]: self } = state.twig;
  // A folder that was ticked or unticked is another row now, often in another place.
  const found = [rows.findIndex((r) => r.key === key), rows.findIndex((r) => self && r.self === self)].find((i) => i >= 0) ?? -1;
  const at = found >= 0 ? found : Math.min(state.twig[`${side} at`] ?? 0, rows.length - 1);
  const box = h("div", { className: "tree", role: "tree", ariaLabel: label, "data-side": side });
  const fold = (row, open) => {
    state.unfolded[open ? "add" : "delete"](row.key);
    drawReview();
  };
  const go = (to) => box.children[Math.max(0, Math.min(rows.length - 1, to))]?.focus();
  box.append(...rows.map((row, i) => {
    const words = [row.name, row.count !== undefined && plural(row.count, noun()), row.detail].filter(Boolean);
    const box2 = row.toggle && h("input", { type: "checkbox", className: "check", tabIndex: -1, ariaHidden: "true", checked: row.checked === "true", indeterminate: row.checked === "mixed", onclick: (e) => { e.preventDefault(); e.stopPropagation(); twig.focus(); row.toggle(row.name); } });
    const naming = state.naming === row.key;
    const twig = h("div", {
      className: "twig", role: "treeitem", tabIndex: i === at ? 0 : -1, "data-key": row.key, ariaLabel: words.join(", "), ariaLevel: String(row.level), title: words.join(", "),
      onfocus: (e) => { if (e.target === twig) point(side, row, i); },
      onclick: (e) => { if (!e.target.matches("input")) twig.focus(); },
      ondblclick: () => { if (row.plan) nameTwig(row); },
      onkeydown: (e) => {
        if (e.target !== twig || e.metaKey || e.ctrlKey || e.altKey) return;
        const parent = () => rows.slice(0, i).findLastIndex((r) => r.level < row.level);
        if (e.key === "ArrowDown") go(i + 1);
        else if (e.key === "ArrowUp") go(i - 1);
        else if (e.key === "Home") go(0);
        else if (e.key === "End") go(rows.length - 1);
        else if (e.key === "ArrowRight" && typeof row.open === "boolean") row.open ? go(i + 1) : fold(row, true);
        else if (e.key === "ArrowLeft") row.open ? fold(row, false) : parent() >= 0 && go(parent());
        else if (e.key === "Enter" && typeof row.open === "boolean") fold(row, !row.open);
        else if (e.key === " ") row.toggle?.(row.name);
        else if (e.key === "F2" && row.plan) nameTwig(row);
        else return;
        e.preventDefault();
      },
    },
    side === "then" && (typeof row.open === "boolean"
      ? h("button", { className: "twist", tabIndex: -1, ariaHidden: "true", ariaExpanded: String(row.open), onclick: (e) => { e.stopPropagation(); twig.focus(); fold(row, !row.open); } }, icon("chevron_right"))
      : h("span", { className: "twist" })),
    side === "then" && (box2 || h("span", { className: "no-check" })),
    row.symbol && icon(row.symbol),
    naming ? nameField(row) : h("span", { className: "name" }, row.name),
    row.plan && !naming && h("button", { className: "icon pencil", tabIndex: -1, ariaHidden: "true", title: "Rename (F2)", onclick: (e) => { e.stopPropagation(); nameTwig(row); } }, icon("edit")),
    h("span", { className: "detail" }, row.detail),
    row.count !== undefined && h("span", { className: "count" }, row.count.toLocaleString()));
    if (typeof row.open === "boolean") twig.ariaExpanded = String(row.open);
    if (row.checked) twig.ariaChecked = row.checked;
    if (row.checked === "false") twig.classList.add("stays");
    return twig;
  }));
  return box;
}

// Marks what belongs to this row in the other tree.
function point(side, row, at) {
  Object.assign(state.twig, { [side]: row.key, [`${side} at`]: at, [`${side} self`]: row.self });
  for (const t of document.querySelectorAll(`.tree[data-side="${side}"] .twig`)) t.tabIndex = t.dataset.key === row.key ? 0 : -1;
  for (const t of document.querySelectorAll(".twig.match")) t.classList.remove("match");
  const { homes, after } = state.plan;
  let keys = row.ids.map((id) => `n${id}`);
  if (side === "now") {
    // The folder itself, or the closest one around it that is on screen.
    let i = homes[row.ids[0]];
    const key = (f) => (f.key === null ? `f${f.id}` : `k${f.key}`);
    while (after[i].parent !== null && !document.querySelector(`.tree[data-side="then"] [data-key="${CSS.escape(key(after[i]))}"]`)) i = after[i].parent;
    keys = [key(after[i])];
  }
  const other = document.querySelector(`.tree[data-side="${side === "now" ? "then" : "now"}"]`);
  const matches = [...other.children].filter((t) => keys.includes(t.dataset.key));
  for (const t of matches) t.classList.add("match");
  matches[0]?.scrollIntoView({ block: "nearest" });
}

function nameTwig(row) {
  state.naming = state.twig.then = row.key;
  drawReview();
}

function nameField(row) {
  const finish = (save) => {
    if (state.naming !== row.key) return;
    const name = input.value.trim();
    state.naming = null;
    input.closest(".twig").focus();
    drawReview();
    if (save && name && name !== row.name) decide((choices) => { choices.names[row.plan] = name; }, `Named ${name}.`);
  };
  const input = h("input", {
    type: "text", value: row.name, maxLength: 60, ariaLabel: `New name for ${row.name}`,
    onkeydown: (e) => {
      e.stopPropagation();
      if (e.key === "Enter" || e.key === "Escape") { e.preventDefault(); finish(e.key === "Enter"); }
    },
    onblur: () => setTimeout(() => { if (document.activeElement !== input && input.isConnected) finish(true); }, 0),
  });
  return input;
}

/* Review of suggested folders for single posts, by folder */

async function review() {
  const answer = await modal("", (close) => {
    const groups = Map.groupBy(state.ai.proposals, (p) => p.into);
    const ticked = new Set(state.ai.proposals.map((p) => p.id));
    const apply = h("button", { className: "primary", onclick: () => close([...ticked]) });
    const updates = [];
    const count = () => {
      for (const update of updates) update();
      apply.textContent = ticked.size ? `File ${plural(ticked.size, "post")}` : "Nothing to file";
      apply.disabled = !ticked.size;
    };
    const box = (posts, label, id) => {
      const input = h("input", { type: "checkbox", className: "check", id, ariaLabel: label, onchange: () => { for (const p of posts) ticked[input.checked ? "add" : "delete"](p.id); count(); } });
      updates.push(() => {
        const on = posts.filter((p) => ticked.has(p.id)).length;
        input.checked = on === posts.length;
        input.indeterminate = on > 0 && on < posts.length;
      });
      return input;
    };
    const sections = [...groups].sort(([, a], [, b]) => b.length - a.length).map(([into, posts], i) => {
      const list = h("ul", { hidden: true, id: `into-${i}` }, ...posts.map((p) => h("li", {}, box([p], undefined, `proposal-${p.id}`),
        h("label", { htmlFor: `proposal-${p.id}` }, h("strong", {}, by(p)), ` ${titleOf(p)}`, h("span", { className: "muted" }, p.change.startsWith("Add") ? "stays in its folder too" : `from ${p.change.split(" → ")[0]}`)))));
      const show = h("button", { className: "soft", ariaExpanded: "false", ariaLabel: `Posts for ${into}`, onclick: () => { list.hidden = !list.hidden; show.ariaExpanded = String(!list.hidden); show.textContent = list.hidden ? "Show" : "Hide"; } }, "Show");
      show.setAttribute("aria-controls", list.id);
      const all = box(posts, `${into}, ${plural(posts.length, "post")}`);
      all.toggleAttribute("data-first", i === 0);
      return h("div", { className: "into" }, h("div", {}, all, h("strong", {}, into), h("span", { className: "count" }, plural(posts.length, "post")), show), list);
    });
    count();
    return [dialogHead("Suggested folders", "Untick what you do not want. You can undo it afterwards.", close, "auto_awesome"),
      h("div", { className: "dialog-body" }, ...sections),
      dialogFoot(h("button", { className: "soft aside", onclick: () => { close(); discardSuggestions(); } }, "Discard all"), h("button", { className: "soft", onclick: () => close() }, "Decide later"), apply)];
  });
  if (!answer) return;
  await change("/api/proposals", { action: "apply", ids: answer }, ({ changed }) => changed === answer.length
    ? `Filed ${plural(changed, "post")}.` : `Filed ${changed} of ${answer.length}. The other posts had moved in the meantime.`);
  loadAi();
}

async function discardSuggestions() {
  const suggestions = state.ai.proposals.map(({ post, from, into }) => ({ post, from, into }));
  try {
    await api("/api/proposals", { action: "dismiss", ids: state.ai.proposals.map((p) => p.id) });
    say(`Discarded ${plural(suggestions.length, "suggestion")}.`, {
      name: "Bring back", run: () => api("/api/proposals", { action: "restore", suggestions }).then(() => { say("The suggestions are back."); return loadAi(); }, fail),
    });
  } catch (error) {
    fail(error);
  }
  await load();
  loadAi();
}
