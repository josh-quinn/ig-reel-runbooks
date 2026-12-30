// The demo's stand-in for the app's server: it answers /api/ from data.js, in the page, and
// no AI runs; every AI answer is prepared and arrives after a short wait.
"use strict";
{
  const data = window.DEMO;
  // Every visit starts the same way. Only the app's own keys go: other pages may share this address.
  for (const key of ["section", "view", "view-runbooks", "closed", "theme", "look"]) localStorage.removeItem(key);
  const all = new Map(data.posts.map((post) => [post.id, post]));
  const code = data.folders.Code;
  const others = Object.entries(data.folders).filter(([name]) => name !== "Code");
  const groups = data.postGroups.groups.map(({ id, name, icon }) => ({ id, name, icon, parent: null, position: null }));
  const named = (name) => groups.find((g) => g.name === name)?.id;
  const home = new Map(Object.entries(data.folders).flatMap(([name, ids]) => ids.map((id) => [id, named(name)])));
  // Two posts of each other folder, and two of code, arrive unsorted, so there is something to organise.
  const loose = new Set([...others.flatMap(([, ids]) => ids.slice(2)), ...code.slice(7)]);
  const state = {
    here: new Map(code.slice(0, 5).map((id) => [id, [home.get(id)]])),
    groups: groups.filter((g) => g.name === "Code").map((g) => ({ ...g })), tidy: null,
    books: new Set(code.slice(0, 5).filter((id) => data.runbook[id])),
    results: {}, proposals: [], undo: [], redo: [], nextId: 100000,
    status: { prompts: [], organising: null, tidying: null, errors: {}, organise_message: null },
    making: { queue: [], step: "", made: [], failed: {}, ended: null },
    asking: { running: false }, talks: [], log: [],
  };
  window.demo = state;

  const posts = () => [...state.here].map(([id, mine]) => ({ ...all.get(id), groups: mine }))
    .sort((a, b) => b.saved_at - a.saved_at);
  const books = () => data.runbooks.filter((r) => state.books.has(r.id));
  const below = (id, list) => [id, ...list.filter((g) => g.parent === id).flatMap((g) => below(g.id, list))];
  const matches = (row, query) => {
    const words = (query.get("q") || "").toLowerCase().split(/\s+/).filter(Boolean);
    const text = [row.caption, row.creator, row.title, row.summary, row.hashtags, ...(row.topics ?? []), ...(row.tags ?? [])].join(" ").toLowerCase();
    const kind = query.get("type");
    return words.every((word) => text.includes(word)) && (!kind || row.kind === kind);
  };
  const within = (rows, group, list) => {
    if (!group) return rows;
    const ids = new Set(list.map((g) => g.id));
    if (group === "unsorted") return rows.filter((row) => !row.groups.some((g) => ids.has(g)));
    const under = below(Number(group), list);
    return rows.filter((row) => row.groups.some((g) => under.includes(g)));
  };
  const counted = (list, rows) => list.map((g) => ({ ...g, count: within(rows, g.id, list).length }));
  const bookGroups = () => {
    const every = data.runbookGroups.groups;
    return counted(every, books()).filter((g) => g.count);
  };
  const waiting = () => posts().filter((p) => code.includes(p.id) && !state.books.has(p.id));
  const step = (label) => {
    const [here, groups] = structuredClone([[...state.here], state.groups]);
    return { label, back: () => { state.here = new Map(here); state.groups = groups; } };
  };
  // Only what the visitor does here is recorded.
  const log = (kind, title, more = {}) => state.log.unshift({ id: state.nextId++, at: Math.floor(Date.now() / 1000), kind, title, detail: "", failed: false, used: null, post: null, question: null, ...more });
  const KINDS_OF = { folders: ["folders"], imports: ["import"], ai: ["question", "prompt", "plan", "filing", "runbook"], runbooks: ["runbook"], problems: [] };
  const happened = (query) => state.log.filter((e) => (!query.get("only") || KINDS_OF[query.get("only")].includes(e.kind)) && (!query.get("before") || e.id < Number(query.get("before"))));
  const totals = () => Object.entries(Object.groupBy(state.log.filter((e) => e.used), (e) => e.kind)).map(([kind, list]) => {
    const sum = Object.fromEntries(["requests", "input", "output"].map((key) => [key, list.reduce((all, e) => all + e.used[key], 0)]));
    return { kind, spans: [sum, sum, sum, sum] };
  });
  const remember = (label) => {
    log("folders", label);
    state.undo.push(step(label));
    if (state.undo.length > 20) state.undo.shift();
    state.redo = [];
  };
  // Goes to the last step of one list and leaves the way back in the other.
  const go = (from, to) => {
    const last = from.pop();
    if (!last) return null;
    to.push(step(last.label));
    last.back();
    log("folders", `${from === state.undo ? "Undo" : "Redo"}: ${last.label}`);
    return last.label;
  };
  const later = (seconds, work) => setTimeout(work, seconds * 1000);
  const answer = (body) => new Response(JSON.stringify(body), { headers: { "Content-Type": "application/json" } });
  const folders = window.demoFolders({ state, all, code: named("Code"), others: others.map(([name]) => named(name)), remember, later });

  function upload() {
    let added = 0;
    for (const g of groups) if (!state.groups.some((have) => have.id === g.id)) state.groups.push({ ...g });
    for (const [id] of all) {
      if (state.here.has(id)) continue;
      state.here.set(id, loose.has(id) ? [] : [home.get(id)]);
      added++;
    }
    return { read: state.here.size, new: added };
  }

  function organise() {
    const unsorted = posts().filter((p) => !p.groups.length);
    state.status.organising = { done: 0, total: unsorted.length };
    state.status.organise_message = null;
    const step = (done) => later(0.4, () => {
      if (!state.status.organising) return;
      if (done < unsorted.length) {
        state.status.organising = { done: done + 1, total: unsorted.length };
        return step(done + 1);
      }
      state.status.organising = null;
      state.proposals = unsorted.flatMap((p) => {
        const into = folders.list().find((g) => g.id === folders.placeFor(p.id, home.get(p.id)))?.path;
        return into ? [{ id: state.nextId++, post: p.id, from: null, into, creator: p.creator, caption: p.caption, change: `Unsorted → ${into}` }] : [];
      });
      if (!unsorted.length) state.status.organise_message = "Everything is already in a folder.";
    });
    step(0);
  }

  function make(ids) {
    state.making = { queue: [...ids], step: "Downloading the video", made: [], failed: {}, ended: null };
    later(2, () => { state.making.step = "Reading the speech and the text on screen"; });
    later(4, () => { state.making.step = "Writing the runbook"; });
    later(6.5, () => {
      const { queue } = state.making;
      const made = queue.filter((id) => data.runbook[id]);
      const failed = Object.fromEntries(queue.filter((id) => !data.runbook[id]).map((id) => [id, "The demo has prepared runbooks for its Code posts only."]));
      for (const id of made) state.books.add(id);
      state.making = { queue: [], step: "", made, failed, ended: null };
    });
  }

  function prompt({ posts: ids, preset, text }) {
    for (const id of ids) {
      const label = preset || "Your prompt";
      state.status.prompts.push([id, label]);
      later(3, () => {
        const post = all.get(id);
        const first = (post.caption || "This post").split("\n")[0];
        const summary = data.runbook[id]?.runbook.summary ?? `Post by ${post.creator}: ${first}`;
        (state.results[id] ||= []).unshift({ id: state.nextId++, label, prompt: text || label, transcript: false, used: used(1, 1900, 420),
          created_at: Math.floor(Date.now() / 1000), text: `${label}\n\n${summary}\n\nThis is a prepared demo answer. In the app, your own Claude account writes it.` });
        state.status.prompts = state.status.prompts.filter(([p, l]) => p !== id || l !== label);
        log("prompt", `Prompt: ${label}`, { used: used(1, 1900, 420), post: { id, creator: post.creator, caption: post.caption } });
      });
    }
  }

  // About what the app reports for such an answer.
  const used = (requests, input, output) => ({ model: "claude-sonnet-5-6", effort: "medium", requests, input, cached: 0, output });

  // Finds posts that hold a longer word of the question. The app lets Claude choose the words and write the answer.
  function ask({ question, conversation }) {
    if (!question.trim()) throw new Error("Write a question first.");
    const words = question.toLowerCase().match(/\p{L}{4,}/gu) ?? [];
    const hits = (post) => words.filter((word) => post.caption.toLowerCase().includes(word)).length;
    const found = posts().filter(hits).sort((a, b) => hits(b) - hits(a)).slice(0, 6)
      .map((post) => ({ ...post, title: data.runbook[post.id]?.runbook.title ?? null }));
    const run = (state.asking = { running: true, question, conversation: conversation ?? null, found: null, ended: null });
    const current = (work) => () => { if (state.asking === run && run.running) work(); };
    later(1.5, current(() => { run.found = found; run.matches = found.length; run.read = 0; }));
    later(4, current(() => {
      let talk = state.talks.find((t) => t.id === conversation);
      if (!talk) state.talks.unshift(talk = { id: state.nextId++, turns: [] });
      const filing = /\bfolder\b/i.test(question) && found.length > 0;
      const turn = { id: state.nextId++, question, enough: true, filing, changes: [], asked_at: Math.floor(Date.now() / 1000), used: used(2, 15800, 940), parts: found.length ? [
        { text: "These saved posts fit your question.", sources: found },
        { text: "This is a prepared demo answer. In the app, your own Claude account reads the posts and writes it.", sources: [] }] : [] };
      if (filing) {
        const called = question.match(/(?:called|named)\s+["']?([^"'.?]+?)["']?(?:\s+with\b.*)?$/i)?.[1];
        turn.parts = [{ text: "This is a prepared demo answer. In the app, Claude picks the posts that you mean.", sources: [] }];
        turn.changes = [{ do: "add_posts", section: "posts", path: called ?? "My collection", to: "", to_new: false, sources: found }];
      }
      talk.turns.push(turn);
      log("question", "Question to Ask AI", { used: turn.used, question: { conversation: talk.id, text: question } });
      Object.assign(run, { running: false, answered: true, conversation: talk.id });
    }));
    return {};
  }

  function reply(path, query, body) {
    const last = path.split("/").pop();
    if (path === "/api/posts") return within(posts().filter((p) => matches(p, query)), query.get("group"), state.groups);
    if (path === "/api/runbooks") return within(books().filter((r) => matches(r, query)), query.get("group"), data.runbookGroups.groups);
    if (path === "/api/unmade") return query.get("which") === "waiting" ? waiting() : [];
    if (path === "/api/groups" && body === undefined) {
      if (query.get("section") === "runbooks") {
        const shown = bookGroups();
        return { total: books().length, unsorted: within(books(), "unsorted", shown).length, groups: shown, undo: null,
                 unmade: { waiting: waiting().length, unavailable: 0, skipped: 0 } };
      }
      return { total: state.here.size, unsorted: within(posts(), "unsorted", state.groups).length,
               groups: counted(folders.list(), posts()), undo: state.undo.at(-1)?.label ?? null, redo: state.redo.at(-1)?.label ?? null, new: [] };
    }
    if (path.startsWith("/api/post/")) {
      const id = Number(last), made = state.books.has(id);
      return { ...data.post[id], activity: state.log.filter((e) => e.post?.id === id), post: { ...all.get(id), groups: state.here.get(id) ?? [] }, comments: [],
               results: state.results[id] ?? [], runbook: made ? data.post[id].runbook : null, reel_status: made ? "noted" : null };
    }
    if (path.startsWith("/api/related/")) {
      return (data.related?.[last] ?? []).filter(({ id }) => state.here.has(id)).map((found) => ({ ...found, title: state.books.has(found.id) ? found.title : null }));
    }
    if (path.startsWith("/api/runbook/")) {
      const id = Number(path.split("/")[3]);
      if (last === "prompt") return { prompt: `Build a small working example from the runbook "${data.post[id].runbook}".` };
      if (last === "develop") return prompt({ posts: [id], preset: "Fuller runbook" }) ?? {};
      return { ...data.runbook[id], results: (state.results[id] ?? []).filter((r) => r.label === "Fuller runbook") };
    }
    if (path === "/api/ai") {
      return structuredClone({ status: state.status, asking: state.asking, making: state.making, proposals: state.proposals, plans: folders.plans(), presets: data.ai.presets,
        updating: data.ai.updating, updated: { any: null, full: null }, update_unavailable: "demo",
        settings_file: "~/.config/jq-tools/reel-runbooks/app.yaml" });
    }
    if (path === "/api/activity") return { entries: happened(query), totals: query.get("before") ? null : totals() };
    if (path === "/api/ahead") return {}; // made-up posts have no video to get ready
    if (path === "/api/ask") return ask(body);
    if (path === "/api/ask/stop") { state.asking.running = false; return {}; }
    if (path === "/api/asked") {
      return state.talks.map(({ id, turns }) => ({ id, question: turns[0].question, questions: turns.length, asked_at: turns.at(-1).asked_at }));
    }
    if (path === "/api/asked/apply") {
      const [{ change: index, posts: chosen }] = body.picks;
      const change = state.talks.flatMap((t) => t.turns).find((t) => t.id === body.question).changes[index];
      remember(`Added ${chosen.length} posts to ${change.path}`);
      let folder = state.groups.find((g) => g.name === change.path && g.parent === null);
      if (!folder) state.groups = [...state.groups, folder = { id: state.nextId++, name: change.path, parent: null, icon: null }];
      for (const id of chosen) state.here.set(id, [...new Set([...(state.here.get(id) ?? []), folder.id])]);
      return {};
    }
    if (path.startsWith("/api/asked/delete/")) { state.talks = state.talks.filter((t) => t.id !== Number(last)); return {}; }
    if (path.startsWith("/api/asked/")) {
      const talk = structuredClone(state.talks.find((t) => t.id === Number(last)) ?? null);
      for (const change of talk?.turns.flatMap((t) => t.changes) ?? []) {
        change.folder = state.groups.find((g) => g.name === change.path && g.parent === null)?.id ?? null;
        change.placed = change.sources.map((s) => s.id).filter((id) => (state.here.get(id) ?? []).includes(change.folder));
        change.state = change.placed.length === change.sources.length ? "done" : "open";
      }
      return talk;
    }
    if (path === "/api/import") return upload();
    if (path === "/api/organise") return organise() ?? {};
    if (path === "/api/tidy" && query.get("section") === "runbooks") {
      const shown = bookGroups();
      return { folders: shown.length, posts: books().length, at_most: 2 + Math.ceil(books().length / 40), enough: shown.length > 1 };
    }
    if (path === "/api/tidy" && body === undefined) return query.get("part") === "size" ? folders.size(Number(query.get("within")) || null) : folders.view();
    if (path === "/api/tidy") {
      if (body.section === "runbooks") throw new Error("The demo has a prepared plan for the folders of posts. The app tidies those of runbooks too.");
      return folders.tidy(body);
    }
    if (path === "/api/stop") { state.status.organising = null; state.status.prompts = []; folders.stop(); return {}; }
    if (path === "/api/prompt") return prompt(body) ?? {};
    if (path === "/api/make/plan") return { plan: { reels: body.posts, made: 0, skipped: 0, unavailable: 0, others: [] }, missing: [] };
    if (path === "/api/make") return make(body.posts) ?? {};
    if (path === "/api/make/stop") { state.making.queue = []; return {}; }
    if (path === "/api/proposals" && body.action === "restore") {
      state.proposals = body.suggestions.map(({ post, from, into }) => {
        const { creator, caption } = all.get(post);
        return { id: state.nextId++, post, from, into, creator, caption, change: `Unsorted → ${into}` };
      });
      return {};
    }
    if (path === "/api/proposals") {
      const chosen = state.proposals.filter((p) => body.ids.includes(p.id));
      if (body.action === "apply") {
        remember(`Applied ${chosen.length} AI ${chosen.length === 1 ? "suggestion" : "suggestions"}`);
        for (const p of chosen) state.here.set(p.post, folders.list().filter((g) => g.path === p.into).map((g) => g.id));
      }
      state.proposals = state.proposals.filter((p) => !body.ids.includes(p.id));
      state.reviewed = true;
      return { changed: chosen.length };
    }
    if (path === "/api/place") {
      // The folders of runbooks are only shown.
      if (![...(body.add ?? []), ...(body.remove ?? [])].every((id) => state.groups.some((g) => g.id === id))) return null;
      const verb = !body.add?.length ? "Removed" : body.only ? "Moved" : "Added";
      remember(`${verb} ${body.posts.length} post${body.posts.length === 1 ? "" : "s"}`);
      for (const id of body.posts) {
        const mine = body.only ? [] : (state.here.get(id) ?? []).filter((g) => !(body.remove ?? []).includes(g));
        state.here.set(id, [...new Set([...mine, ...(body.add ?? [])])]);
      }
      return {};
    }
    if (path === "/api/undo") return { undone: go(state.undo, state.redo) };
    if (path === "/api/redo") return { redone: go(state.redo, state.undo) };
    if (path === "/api/groups") return folders.change(body);
    if (path.startsWith("/api/results/delete/")) {
      for (const id in state.results) state.results[id] = state.results[id].filter((r) => r.id !== Number(last));
      return {};
    }
    return null;
  }

  const real = window.fetch.bind(window);
  window.fetch = async (input, options) => {
    if (!String(input).startsWith("/api/")) return real(input, options);
    const url = new URL(input, location.origin);
    const body = options?.body ? JSON.parse(options.body) : undefined;
    let error = "The demo does not do this. The app does.";
    try {
      const got = reply(url.pathname, url.searchParams, body);
      if (got !== null) return answer(got);
    } catch (refused) {
      error = refused.message;
    }
    return new Response(JSON.stringify({ error }), { status: 400 });
  };
}
