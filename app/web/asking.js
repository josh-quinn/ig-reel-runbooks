// Questions to the whole library: the view with its conversations, answers and sources. Uses the helpers of app.js.
"use strict";

const EXAMPLES = ["Find hikes I saved", "Give me 5 ideas for a date", "What can I cook in 20 minutes?", "Make a folder with my hikes", "Merge folders about the same thing"];

const asking = () => state.ai.asking ?? { running: false };
// Whether the question being worked on, or the last one, belongs to the conversation on screen.
const isMine = (now) => Boolean(now.question) && (now.conversation ?? null) === (state.talk?.id ?? null);

/* Coming and going */

// Without `id` it is the start, with room for a new question. `from` is the section to go back to.
async function openAsk(id = null, push = true, from = state.asking ? state.askedFrom : state.section) {
  let talk = null;
  try {
    if (id) talk = await api(`/api/asked/${id}`);
    state.talks = await api("/api/asked");
  } catch (error) {
    return fail(error);
  }
  // Sources open in the panel of the Posts section.
  if (runbooks()) await openSection("posts");
  const fresh = !state.asking;
  Object.assign(state, { asking: true, activity: null, askedFrom: from, talk, reading: false, review: false, open: null, detail: null });
  // A question without an answer can be sent again, and words in the search box can become one.
  const last = asking();
  if (!state.question && last.ended && isMine(last)) state.question = last.question;
  if (!state.question && fresh && !id) state.question = state.text.trim();
  state.selected.clear();
  if (push) history.pushState({ ask: { id, from } }, "");
  render();
  drawPanel();
  $("main").scrollTop = 0;
  if (talk) showTurn(talk.turns.length - 1);
  else $("#question").focus();
}

async function closeAsk() {
  Object.assign(state, { asking: false, talk: null, question: "" });
  $("main").focus();
  await openSection(state.askedFrom ?? "posts", { open: null });
}

// The question at the top, so that its answer is read from the start.
function showTurn(index) {
  const heading = document.querySelectorAll(".turn h2")[index];
  heading?.scrollIntoView({ block: "start" });
  heading?.focus({ preventScroll: true });
}

/* Asking */

async function sendQuestion(question) {
  if (!question.trim()) return $("#question").focus();
  try {
    await api("/api/ask", { question, conversation: state.talk?.id ?? null });
  } catch (error) {
    return fail(error);
  }
  state.question = "";
  await loadAi();
  $(".turn.pending")?.scrollIntoView({ block: "nearest" });
}

const stopQuestion = () => api("/api/ask/stop", {}).then(loadAi, fail);

async function followAsking(before = { running: false }, now = { running: false }) {
  if (JSON.stringify(before) === JSON.stringify(now)) return;
  const done = before.running && !now.running;
  const answered = done && now.answered;
  if (!state.asking) {
    if (done && now.ended) say("Your question has no answer yet.", { name: "See why", run: () => openAsk(now.conversation) });
    else if (answered) say("Your answer is ready.", { name: "Open", run: () => openAsk(now.conversation) });
    return;
  }
  // Only while its conversation is still on screen.
  const here = isMine(before);
  if (done && here && !answered && !state.question) state.question = now.question;
  if (answered && here) {
    try {
      const talk = await api(`/api/asked/${now.conversation}`);
      if (!state.asking || !isMine(before)) return;
      state.talk = talk;
      history.replaceState({ ask: { id: talk.id, from: state.askedFrom } }, "");
      drawAsk();
      showTurn(talk.turns.length - 1);
      announce("The answer is ready.");
      return;
    } catch (error) {
      fail(error);
    }
  } else if (answered) say("Your answer is ready.", { name: "Open", run: () => openAsk(now.conversation) });
  if (now.running && now.found && !before.found) announce(writing(now));
  drawAsk();
}

async function forget(talk) {
  if (!(await confirm("Delete this conversation?", "Its questions and answers are deleted. This cannot be undone. Your posts stay.", "Delete"))) return;
  try {
    await api(`/api/asked/delete/${talk.id}`, {});
  } catch (error) {
    return fail(error);
  }
  if (state.talk) return history.back();
  state.talks = state.talks.filter((t) => t.id !== talk.id);
  drawAsk();
  $("#question").focus();
}

/* The view */

const writing = ({ matches, read }) => (!matches ? "Writing the answer..."
  : read && read < matches ? `Read ${read.toLocaleString()} of ${plural(matches, "saved item")} that can fit...` : `Reading ${plural(matches, "saved item")} that can fit and writing the answer...`);

function questionForm() {
  const busyNow = asking().running;
  const field = h("textarea", {
    id: "question", rows: state.talk ? 1 : 2, maxLength: 2000, value: state.question, "data-key": "question",
    placeholder: state.talk ? "Ask a follow-up..." : "What are you looking for, or what do you want to plan?", ariaLabel: state.talk ? "Follow-up question" : "Question",
    oninput: (e) => { state.question = e.target.value; },
    onkeydown: (e) => {
      if (e.key !== "Enter" || e.shiftKey || e.isComposing) return;
      e.preventDefault();
      if (!asking().running) sendQuestion(field.value);
    },
  });
  return h("form", { className: "question", onsubmit: (e) => { e.preventDefault(); sendQuestion(field.value); } }, field,
    h("button", { className: "primary", disabled: busyNow, title: "Uses your own Claude account. Enter sends, Shift-Enter starts a new line." }, icon("arrow_upward"), "Ask"));
}

// `why` says what connects it to the item on screen.
function sourceCard(source, why = "", go = async () => { await open(source.id); markSource(); }) {
  return h("button", {
    className: "source", "data-id": source.id, "data-key": `source ${source.id}`, title: titleOf(source),
    onclick: go,
  }, picture(source), h("span", { className: "about" },
    h("span", { className: "name" }, titleOf(source)),
    h("span", { className: "from" }, h("span", { className: "creator" }, by(source)), source.title && tag("Runbook")),
    why && h("span", { className: "why" }, why)));
}

function markSource() {
  for (const card of document.querySelectorAll(".source")) card.ariaCurrent = String(Number(card.dataset.id) === state.open);
}

const cites = (sources) => h("div", { className: "cites", role: "group", ariaLabel: "From your library" }, ...sources.map((source) => sourceCard(source)));

/* Changes to folders. Nothing happens until the owner presses the button. */

// How many posts of a change are shown before the owner asks for all.
const FIRST = 12;
// What the owner unticked of each answer: posts by change and number, and whole changes. And the changes shown in full.
const unpicked = new Set();
const unfolded = new Set();

const aboutPosts = (change) => Boolean(change.sources);
const word = ({ section }) => (section === "runbooks" ? "runbook" : "post");
const changeKey = (turnId, index) => `${turnId} ${index}`;
const openPosts = (change) => change.sources.filter((s) => !change.placed.includes(s.id));
const chosenPosts = (change, key) => openPosts(change).filter((s) => !unpicked.has(`${key} ${s.id}`));
const isChosen = (change, key) => change.state === "open" && (aboutPosts(change) ? chosenPosts(change, key).length > 0 : !unpicked.has(key));

const CHANGES = {
  add_posts: { icon: "create_new_folder", name: ({ path }) => `Add to ${path}` },
  move_posts: { icon: "drive_file_move", name: ({ path }) => `Move to ${path}` },
  take_out_posts: { icon: "content_cut", name: ({ path }) => `Take out of ${path}` },
  create_folder: { icon: "create_new_folder", name: ({ path }) => `Create ${path}` },
  rename_folder: { icon: "edit", name: ({ path, to }) => `Rename ${path} to ${to}` },
  move_folder: { icon: "drive_file_move", name: ({ path, to }) => (to ? `Move the folder ${path} into ${to}` : `Move the folder ${path} to the top level`) },
  merge_folder: { icon: "call_merge", name: ({ path, to }) => `Merge ${path} into ${to}` },
  delete_folder: { icon: "delete", name: ({ path }) => `Delete the folder ${path}` },
};

function changeNote(change) {
  const what = word(change);
  if (change.state === "gone") return "This folder is no longer there.";
  if (change.state !== "open") return "";
  // Those in no folder have none to stay in or to leave.
  if (["add_posts", "move_posts"].includes(change.do) && change.section === "posts" && !change.sources.some((s) => s.groups.length)) return "";
  if (change.do === "add_posts") return "They also stay in the folders they are in now.";
  if (change.do === "move_posts") return change.from ? `They leave ${change.from} and the folders inside it, and stay in all others.` : "They leave all folders they are in now.";
  if (change.do === "take_out_posts") return "They stay in their other folders. One without any becomes unsorted.";
  if (change.do === "merge_folder") {
    const along = [change.count && plural(change.count, what), change.inside && `${plural(change.inside, "folder")} inside it`].filter(Boolean);
    return along.length ? `Takes along ${along.join(" and ")}.` : "It is empty.";
  }
  if (change.do === "delete_folder" && !change.count) return change.inside ? "The folders inside it move up." : "It is empty.";
  if (change.do === "delete_folder") return change.loose ? `${plural(change.loose, what)} in no other folder ${change.loose === 1 ? "becomes" : "become"} unsorted. No ${what} is deleted.` : `No ${what} is deleted.`;
  return "";
}

const isNew = (change) => change.state === "open" && (["add_posts", "move_posts"].includes(change.do) ? change.folder === null : change.to_new);

function changeItem(turnId, change, index, alone) {
  const key = changeKey(turnId, index);
  const { icon: sign, name } = CHANGES[change.do];
  const open = change.state === "open";
  const flip = (item, on) => (on ? unpicked.delete(item) : unpicked.add(item));
  const chosen = isChosen(change, key);
  const all = () => {
    for (const item of aboutPosts(change) ? openPosts(change).map((s) => `${key} ${s.id}`) : [key]) flip(item, !chosen);
    drawAsk();
  };
  const note = changeNote(change);
  const posts = change.sources ?? [];
  const shown = unfolded.has(key) ? posts : posts.slice(0, FIRST);
  return h("li", { className: `change-item${open && !chosen ? " off" : ""}` },
    h("h3", {},
      open && !alone ? h("input", { type: "checkbox", checked: chosen, ariaLabel: name(change), "data-key": `pick ${key}`, onchange: all }) : icon(open ? sign : change.state === "done" ? "check" : "block"),
      h("span", {}, name(change)), isNew(change) && tag("New folder"), change.state === "done" && tag("Done"),
      aboutPosts(change) && h("span", { className: "count" }, plural(posts.length, word(change)))),
    note && h("p", { className: "little" }, note),
    posts.length > 0 && h("div", { className: "cites" }, ...shown.map((source) => h("div", { className: "pick" },
      change.placed.includes(source.id) ? icon("check", "in") : h("input", {
        type: "checkbox", checked: !unpicked.has(`${key} ${source.id}`), ariaLabel: titleOf(source), "data-key": `pick ${key} ${source.id}`,
        onchange: (e) => { flip(`${key} ${source.id}`, e.target.checked); drawAsk(); } }),
      sourceCard(source)))),
    h("div", { className: "change-foot" },
      posts.length > FIRST && h("button", { className: "soft", "data-key": `all ${key}`, ariaExpanded: String(unfolded.has(key)),
        onclick: () => { unfolded.has(key) ? unfolded.delete(key) : unfolded.add(key); drawAsk(); } }, unfolded.has(key) ? "Show fewer" : `Show all ${posts.length}`),
      change.folder !== null && (aboutPosts(change) || change.state === "done") && h("button", { className: "soft", "data-key": `show ${key}`, onclick: () => showFolder(change.section, change.folder) }, "Open folder")));
}

function changesCard(turnId, changes) {
  const chosen = changes.map((change, index) => ({ change, index, key: changeKey(turnId, index) })).filter(({ change, key }) => isChosen(change, key));
  const open = changes.some((change) => change.state === "open");
  const picks = chosen.map(({ change, index, key }) => ({ change: index, posts: aboutPosts(change) ? chosenPosts(change, key).map((s) => s.id) : [] }));
  return h("section", { className: "change", ariaLabel: "Proposed changes" },
    h("ol", {}, ...changes.map((change, index) => changeItem(turnId, change, index, changes.length === 1))),
    open && h("div", { className: "change-foot last" },
      h("button", { className: "primary", disabled: !chosen.length, "data-key": `apply ${turnId}`, onclick: () => change("/api/asked/apply", { question: turnId, picks }) }, applyName(chosen, picks)),
      h("p", { className: "little" }, "One step, which Undo takes back.")));
}

function applyName(chosen, picks) {
  if (chosen.length !== 1) return chosen.length ? `Apply ${chosen.length} changes` : "Apply";
  const [{ change }] = chosen;
  const posts = plural(picks[0].posts.length, word(change));
  return {
    add_posts: change.folder === null ? `Create folder and add ${posts}` : `Add ${posts}`,
    move_posts: change.folder === null ? `Create folder and move ${posts}` : `Move ${posts}`,
    take_out_posts: `Take out ${posts}`, create_folder: "Create folder", rename_folder: "Rename folder", move_folder: "Move folder", merge_folder: "Merge folders", delete_folder: "Delete folder",
  }[change.do];
}

// A plan is made in the background and reviewed like one from "Tidy folders".
function planCard(turnId, { section, within, path, note, size }) {
  const now = state.ai.plans[section];
  const running = Boolean(state.ai.status.tidying);
  const ready = now?.state === "ready" && now.note === note && (now.within ?? null) === within;
  const what = word({ section });
  return h("section", { className: "change", ariaLabel: "Proposed plan" },
    h("h3", {}, icon("auto_awesome"), h("span", {}, path ? `Organize ${path}` : `Tidy all folders of ${section}`)),
    note && h("p", {}, note),
    size ? h("p", { className: "little" }, `Claude looks at ${plural(size.folders, "folder")} with ${plural(size.posts, what)} and plans which folders there should be. At most ${plural(size.at_most, "request")}, on your own Claude account. Nothing moves until you have reviewed it.`,
      !ready && !running && ["ready", "failed"].includes(now?.state) && " This replaces the plan that is waiting.")
      : h("p", { className: "little" }, "There is nothing left to plan here."),
    h("div", { className: "change-foot" },
      ready ? h("button", { className: "primary", "data-key": `plan ${turnId}`, onclick: () => showPlan(section) }, "Review the plan")
        : size && h("button", { className: "primary", disabled: running, "data-key": `plan ${turnId}`, onclick: () => api("/api/tidy", { section, action: "start", note, within }).then(loadAi, fail) }, running ? "Planning..." : "Make the plan")));
}

// Its own step in the history, so Back returns to the conversation.
async function showPlan(section) {
  Object.assign(state, { talk: null, question: "" });
  await openSection(section, { open: null });
  await openReview();
}

async function showFolder(section, folder) {
  history.pushState({}, ""); // Back returns to the conversation.
  Object.assign(state, { talk: null, question: "" });
  await openSection(section, { ...Object.fromEntries(["text", "kind", "type", "tag", "date"].map((key) => [key, ""])), open: null, group: String(folder) });
}

function turn({ id, question, parts, changes = [], plan, filing, enough, asked_at, used }) {
  const plain = parts.map((p) => p.text).join("\n\n");
  return h("section", { className: "turn" },
    h("h2", { tabIndex: -1, title: day(asked_at) }, question),
    !parts.length && !changes.length && !plan && h("p", { className: "little" }, "Nothing in your library fits this. Try other words, or ask about something broader."),
    parts.length > 0 && !enough && !changes.length && h("p", { className: "little" }, "Your library holds little about this."),
    ...parts.map((part, i) => h("div", { className: "part" },
      // An opening remark that nothing was found needs no such mark.
      !part.sources.length && !filing && (enough || i > 0) && h("p", { className: "label" }, "Not from your library"),
      h("div", { className: "answer" }, ...markdown(part.text)),
      part.sources.length > 0 && cites(part.sources))),
    changes.length > 0 && changesCard(id, changes),
    plan && planCard(id, plan),
    parts.length > 0 && h("div", {}, h("button", { className: "soft", "data-key": `copy ${question}`, onclick: () => copy(plain) }, icon("content_copy"), "Copy answer")),
    usedLine(used));
}

function runningTurn(now) {
  return h("section", { className: "turn pending" },
    h("h2", {}, now.question),
    h("div", { className: "progress" }, h("span", { className: "spinner" }), h("p", {}, now.found ? writing(now) : "Searching your library..."),
      h("button", { className: "soft", onclick: stopQuestion }, "Stop")),
    now.found?.length > 0 && cites(now.found));
}

function earlier() {
  if (!state.talks.length) return null;
  return h("section", { className: "talks" }, h("h3", { className: "label" }, "Earlier questions"),
    h("ul", {}, ...state.talks.map((talk) => h("li", {},
      h("button", { className: "talk", "data-key": `talk ${talk.id}`, onclick: () => openAsk(talk.id) },
        h("span", { className: "name" }, talk.question),
        h("span", { className: "when" }, `${talk.questions > 1 ? `${talk.questions} questions, ` : ""}${day(talk.asked_at)}`)),
      h("button", { className: "icon", ariaLabel: `Delete ${talk.question}`, title: "Delete", onclick: () => forget(talk) }, icon("delete"))))));
}

function drawAsk() {
  const now = asking();
  const mine = isMine(now);
  const { talk } = state;
  draw($("main"), h("div", { className: "reading asking" },
    h("div", { className: "reading-bar" },
      h("button", { className: "back", title: "Back (Esc)", onclick: () => history.back() }, icon("arrow_upward", "left"), h("span", {}, "Back")),
      talk && h("button", { className: "soft", onclick: () => openAsk() }, icon("add"), "New question"),
      talk && h("button", { className: "soft", onclick: () => forget(talk) }, "Delete")),
    !talk && !(mine && now.running) && h("div", { className: "reading-title" }, h("h2", {}, "Ask your library"),
      h("p", {}, "Ask in your own words. Claude looks through your posts and runbooks and shows which ones the answer comes from. It can also suggest a folder for them, which you check first.")),
    ...(talk?.turns ?? []).map(turn),
    mine && now.running && runningTurn(now),
    mine && now.ended && h("p", { className: "error", role: "alert" }, `No answer: ${now.ended}`),
    mine && now.ended && now.used && usedLine(now.used),
    !(mine && now.running) && questionForm(),
    !talk && !now.running && h("div", { className: "presets" }, ...EXAMPLES.map((text) => h("button", {
      className: "soft", onclick: () => { state.question = text; drawAsk(); $("#question").focus(); },
    }, text))),
    !talk && earlier()));
  markSource();
}
