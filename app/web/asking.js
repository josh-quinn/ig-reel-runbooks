// Questions to the whole library: the view with its conversations, answers and sources. Uses the helpers of app.js.
"use strict";

const EXAMPLES = ["Find hikes I saved", "Give me 5 ideas for a date", "What can I cook in 20 minutes?", "Make a folder with my hikes"];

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
  Object.assign(state, { asking: true, askedFrom: from, talk, reading: false, review: false, open: null, detail: null });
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

const writing = (now) => (now.found.length ? "Reading the best matches and writing the answer..." : "Nothing found.");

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

function sourceCard(source) {
  return h("button", {
    className: "source", "data-id": source.id, "data-key": `source ${source.id}`, title: titleOf(source),
    onclick: async () => { await open(source.id); markSource(); },
  }, picture(source), h("span", { className: "about" },
    h("span", { className: "name" }, titleOf(source)),
    h("span", { className: "from" }, h("span", { className: "creator" }, by(source)), source.title && tag("Runbook"))));
}

function markSource() {
  for (const card of document.querySelectorAll(".source")) card.ariaCurrent = String(Number(card.dataset.id) === state.open);
}

const cites = (sources) => h("div", { className: "cites", role: "group", ariaLabel: "From your library" }, ...sources.map(sourceCard));

/* Posts to put in a folder. Nothing happens until the owner presses the button. */

// The posts that the owner unticked, for each proposed change.
const unpicked = new Map();

function changeCard(turnId, change, index) {
  const { path, folder, moves, section, sources, placed, cut } = change;
  const key = `${turnId} ${index}`;
  const off = unpicked.get(key) ?? unpicked.set(key, new Set()).get(key);
  const open = sources.filter((s) => !placed.includes(s.id));
  const chosen = open.filter((s) => !off.has(s.id));
  const word = section === "runbooks" ? "runbook" : "post";
  const label = `${moves ? "Move" : "Add"} ${plural(chosen.length, word)}`;
  const toggle = (id) => { off.has(id) ? off.delete(id) : off.add(id); drawAsk(); };
  return h("section", { className: "change", ariaLabel: `Folder ${path}` },
    h("h3", {}, icon("folder_open"), h("span", {}, path), folder === null && tag("New folder")),
    open.length > 0 && h("p", { className: "little" }, moves ? "They leave the folders they are in now." : "They also stay in the folders they are in now.",
      cut && " Chosen from the best matches, so there can be more."),
    h("div", { className: "cites" }, ...sources.map((source) => h("div", { className: "pick" },
      placed.includes(source.id) ? icon("check", "in") : h("input", {
        type: "checkbox", checked: !off.has(source.id), ariaLabel: titleOf(source), "data-key": `pick ${key} ${source.id}`, onchange: () => toggle(source.id) }),
      sourceCard(source)))),
    h("div", { className: "change-foot" },
      (chosen.length > 0 || !placed.length) && h("button", { className: "primary", disabled: !chosen.length, "data-key": `apply ${key}`,
        onclick: () => applyChange(turnId, index, chosen.map((s) => s.id), `${moves ? "Moved" : "Added"} ${plural(chosen.length, word)} to ${path}.`) },
      folder === null ? `Create folder and ${label.toLowerCase()}` : label),
      placed.length > 0 && h("p", { className: "little", role: "status" }, open.length ? `${placed.length} of ${plural(sources.length, word)} already there` : `${plural(placed.length, word)} in this folder`),
      folder !== null && h("button", { className: "soft", "data-key": `show ${key}`, onclick: () => showFolder(section, folder) }, "Open folder")));
}

async function applyChange(question, index, posts, text) {
  await change("/api/asked/apply", { question, change: index, posts }, () => text);
}

async function showFolder(section, folder) {
  history.pushState({}, ""); // Back returns to the conversation.
  Object.assign(state, { talk: null, question: "" });
  await openSection(section, { ...Object.fromEntries(["text", "kind", "type", "tag", "date"].map((key) => [key, ""])), open: null, group: String(folder) });
}

function turn({ id, question, parts, changes = [], filing, enough, asked_at, used }) {
  const plain = parts.map((p) => p.text).join("\n\n");
  return h("section", { className: "turn" },
    h("h2", { tabIndex: -1, title: day(asked_at) }, question),
    !parts.length && !changes.length && h("p", { className: "little" }, "Nothing in your library fits this. Try other words, or ask about something broader."),
    parts.length > 0 && !enough && !changes.length && h("p", { className: "little" }, "Your library holds little about this."),
    ...parts.map((part, i) => h("div", { className: "part" },
      // An opening remark that nothing was found needs no such mark.
      !part.sources.length && !filing && (enough || i > 0) && h("p", { className: "label" }, "Not from your library"),
      h("div", { className: "answer" }, ...markdown(part.text)),
      part.sources.length > 0 && cites(part.sources))),
    ...changes.map((change, i) => changeCard(id, change, i)),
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
