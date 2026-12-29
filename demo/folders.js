// The folders of the demo: every change that the sidebar offers, and one prepared plan for "Tidy folders" and "Organize folder".
// What a plan does follows the app (app/src/tidy.rs), so unticking and renaming in the review work here too.
"use strict";
window.demoFolders = ({ state, all, code, others, remember, later }) => {
  const at = (id) => state.groups.find((g) => g.id === id);
  const parentOf = (id) => at(id)?.parent ?? null;
  const around = (id) => (id === null ? [] : [id, ...around(parentOf(id))]);
  // The ones that have a place come first, then the others by name.
  const rank = (a, b) => (a.position === null) - (b.position === null) || a.position - b.position || a.name.localeCompare(b.name);
  const beside = (parent) => state.groups.filter((g) => g.parent === parent).sort(rank);
  const ownPosts = (id) => [...state.here].filter(([, mine]) => mine.includes(id)).map(([post]) => post);
  const list = (parent = null, path = "") => beside(parent).flatMap((g) => [{ ...g, path: path + g.name }, ...list(g.id, `${path}${g.name} / `)]);

  /* Changes by hand */

  const taken = (name, parent, except) => state.groups.some((g) => g.id !== except && g.parent === parent && g.name.toLowerCase() === name.toLowerCase());
  const needFree = (name, parent, except) => {
    if (taken(name, parent, except)) throw new Error(`There is already a folder named ${name} there. Merge the two, or rename one first.`);
  };
  const needOutside = (id, into) => {
    if (around(into).includes(id)) throw new Error("A folder cannot go inside itself.");
  };
  function add(name, parent = null, position = null) {
    const id = state.nextId++;
    state.groups.push({ id, name, parent, position, icon: null });
    return id;
  }
  function put(id, parent) {
    const group = at(id);
    const { name } = group;
    for (let n = 2; taken(group.name, parent, id); n++) group.name = `${name} ${n}`;
    Object.assign(group, { parent, position: null });
  }
  function remove(id, heir) {
    const inner = beside(id).map((g) => g.id);
    state.groups = state.groups.filter((g) => g.id !== id);
    for (const [post, mine] of state.here) state.here.set(post, mine.filter((g) => g !== id));
    for (const child of inner) put(child, heir);
  }
  const goes = (name, into) => `Moved ${name} ${into === null ? "to the top level" : `into ${at(into).name}`}`;

  const actions = {
    create({ name, parent }) {
      needFree(name, parent ?? null);
      remember(`Created ${name}`);
      return { id: add(name, parent ?? null) };
    },
    rename({ id, name }) {
      needFree(name, parentOf(id), id);
      remember(`Renamed to ${name}`);
      at(id).name = name;
    },
    icon({ id, icon }) {
      remember(`Changed the icon of ${at(id).name}`);
      at(id).icon = icon;
    },
    move({ id, into }) {
      needOutside(id, into);
      needFree(at(id).name, into, id);
      remember(goes(at(id).name, into));
      Object.assign(at(id), { parent: into, position: null });
    },
    order({ id, into, before }) {
      needOutside(id, into);
      needFree(at(id).name, into, id);
      const order = beside(into).map((g) => g.id).filter((g) => g !== id);
      order.splice(before === null ? order.length : order.indexOf(before), 0, id);
      remember(parentOf(id) === into ? `Moved ${at(id).name}` : goes(at(id).name, into));
      at(id).parent = into;
      order.forEach((g, i) => { at(g).position = i + 1; });
    },
    combine({ id, onto }) {
      needOutside(id, onto);
      const [from, to] = [at(id), at(onto)];
      remember(`Combined ${to.name} and ${from.name}`);
      const made = add(`${to.name} and ${from.name}`, to.parent, to.position);
      put(onto, made);
      put(id, made);
      return { id: made };
    },
    merge({ id, into }) {
      needOutside(id, into);
      remember(`Merged ${at(id).name} into ${at(into).name}`);
      for (const post of ownPosts(id)) state.here.set(post, [...new Set([...state.here.get(post), into])]);
      remove(id, into);
    },
    delete({ id }) {
      remember(`Deleted the folder ${at(id).name}`);
      remove(id, parentOf(id));
    },
  };
  // The folders of runbooks are only shown.
  const change = (body) => (body.section === "runbooks" || (body.id && !at(body.id)) ? null : actions[body.action]?.(body) ?? {});

  /* The prepared plan */

  const TREE = [["code", "Code"], ["agents", "AI agents", "code"], ["tools", "Models and tools", "code"], ["culture", "Culture"],
    ["art", "Art", "culture"], ["music", "Music", "culture"], ["outdoors", "Outdoors"], ["food", "Food"]].map(([key, name, parent = null]) => ({ key, name, parent }));
  const topic = (post) => (/agent/i.test(all.get(post).caption) ? "agents" : "tools");
  const none = () => ({ folders: [], posts: [], names: {} });

  function plan(within) {
    const root = within && "here";
    const tree = within
      ? [{ key: root, name: at(within).name, parent: null }, ...TREE.filter((p) => p.parent === "code").map((p) => ({ ...p, parent: root }))]
      : TREE;
    const homes = new Map();
    for (const g of list()) {
      if (within && !around(g.id).includes(within)) continue;
      const known = g.id === within ? root : g.id === code ? "code" : ["art", "music", "outdoors", "food"][others.indexOf(g.id)];
      const same = tree.find((p) => p.name === g.name && p.parent === (g.parent === null ? null : homes.get(g.parent)));
      const key = known ?? same?.key;
      if (key) homes.set(g.id, key);
    }
    return { tree, homes, split: root ?? "code", root };
  }

  // The new folders in the order of the sidebar, and for each present folder its place among them.
  function outcome({ tree, homes, split, root }, choices) {
    const active = new Map([...homes].filter(([id]) => !choices.folders.includes(id)));
    const back = new Set(choices.posts.map(String));
    const content = new Map();
    const into = (key) => content.get(key) ?? content.set(key, { from: [], posts: new Set() }).get(key);
    for (const [id, key] of active) {
      into(key).from.push(id);
      for (const post of ownPosts(id)) into(key === split && !back.has(`${id},${post}`) ? topic(post) : key).posts.add(post);
    }
    const planned = (key) => tree.find((p) => p.key === key);
    const needed = new Set([...content.keys()].flatMap(function up(key) { return key === null ? [] : [key, ...up(planned(key).parent)]; }));
    const made = state.groups.filter((g) => !active.has(g.id))
      .map((g) => ({ id: g.id, key: null, name: g.name, above: g.parent, icon: g.icon, position: g.position, from: [g.id], posts: new Set(ownPosts(g.id)) }));
    const kept = new Map(made.map((f) => [f.id, f]));
    const byKey = new Map();
    const rootId = [...homes].find(([, key]) => key === root)?.[0];
    for (const { key, name, parent } of tree.filter((p) => needed.has(p.key))) {
      const { from, posts } = into(key);
      const now = from.length ? at(from[0]) : null;
      const outer = key === root ? parentOf(rootId) : parent && byKey.get(parent);
      const called = choices.names[key] ?? name;
      const there = key === root ? kept.get(rootId) : made.find((f) => f.key === null && f.name.toLowerCase() === called.toLowerCase() && (f.above === outer || kept.get(f.above) === outer));
      if (there) {
        there.from.push(...from);
        for (const post of posts) there.posts.add(post);
        byKey.set(key, there);
        continue;
      }
      const folder = { id: now?.id ?? null, key, name: called, above: outer, icon: now?.icon ?? null, position: null, from, posts };
      // Only a folder that stays on its level keeps the place that it was given there.
      if (now && now.parent === (outer?.id ?? outer)) folder.position = now.position;
      made.push(folder);
      byKey.set(key, folder);
    }
    for (const f of made) if (typeof f.above === "number") f.above = kept.get(f.above) ?? byKey.get(active.get(f.above)) ?? null;
    const walk = (above) => made.filter((f) => f.above === above).sort(rank).flatMap((f) => [f, ...walk(f)]);
    const folders = walk(null);
    const place = (id) => folders.indexOf(active.has(id) ? byKey.get(active.get(id)) : kept.get(id));
    return { folders, homes: Object.fromEntries(state.groups.map((g) => [g.id, place(g.id)])) };
  }

  function rows(folders, only) {
    const inside = (f) => new Set([...f.posts, ...folders.filter((c) => c.above === f).flatMap((c) => [...inside(c)])]);
    const shown = only ? folders.filter((f) => { for (let up = f; up; up = up.above) if (up === only) return true; return false; }) : folders;
    return shown.map((f) => ({ id: f.id, key: f.key, name: f.name, parent: f === only || !f.above ? null : shown.indexOf(f.above), icon: f.icon,
      from: f.from, posts: Object.fromEntries([...f.posts].map((post) => [post, "import"])), count: inside(f).size }));
  }

  function view() {
    const { within, choices, state: now, reason } = state.tidy;
    if (within && !at(within)) throw new Error("The folder of this plan no longer exists.");
    const made = plan(within);
    const [before, after] = [outcome({ ...made, homes: new Map() }, none()), outcome(made, choices)];
    const root = ({ folders, homes }) => within && folders[homes[within]];
    const shown = rows(after.folders, root(after));
    const first = within ? after.folders.indexOf(root(after)) : 0;
    const ids = state.groups.map((g) => g.id).filter((id) => !within || around(id).includes(within));
    const sorted = [...made.homes].filter(([, key]) => key === made.split).flatMap(([folder]) => ownPosts(folder).map((post) => ({
      folder, post, to: topic(post), by_owner: false, creator: all.get(post).creator, caption: all.get(post).caption.slice(0, 200) })));
    return { state: now, reason, within, choices, before: rows(before.folders, root(before)), after: shown,
      homes: Object.fromEntries(ids.map((id) => [id, after.homes[id] - first])), sorted, misses: [] };
  }

  const running = () => state.tidy?.state === "planning";
  function run(done) {
    const mine = state.tidy;
    mine.state = "planning";
    state.status.tidying = { section: "posts", done, total: done ? 2 : 0 };
    const steps = [() => { state.status.tidying = { section: "posts", done: 0, total: 2 }; }, () => { state.status.tidying = { section: "posts", done: 1, total: 2 }; },
      () => { state.status.tidying = null; mine.state = "ready"; mine.reason = null; }];
    steps.forEach((step, i) => later(1.4 * (i + 1), () => { if (state.tidy === mine && running()) step(); }));
  }

  const tidying = {
    start({ within = null }) {
      if (running()) throw new Error("AI is already planning folders.");
      if (within && within !== code) throw new Error("The demo has a prepared plan for Code and for all folders. The app plans any folder.");
      state.tidy = { within, choices: none(), reason: null };
      run(0);
    },
    continue() { run(1); },
    choose({ choices }) {
      state.tidy.choices = choices;
      return view();
    },
    discard() { Object.assign(state.tidy, { was: state.tidy.state, state: "discarded" }); },
    restore() { state.tidy.state = state.tidy.was; },
    apply() {
      const { within, choices } = state.tidy;
      const { folders } = outcome(plan(within), choices);
      remember(within ? `Organized ${at(within).name}` : "Tidied the folders of posts");
      for (const f of folders) f.id ??= state.nextId++;
      state.groups = folders.map((f) => ({ id: f.id, name: f.name, parent: f.above?.id ?? null, position: f.position, icon: f.icon }));
      for (const [post, mine] of state.here) if (mine.length) state.here.set(post, folders.filter((f) => f.posts.has(post)).map((f) => f.id));
      state.tidy.state = "applied";
    },
  };

  function size(within) {
    const ids = state.groups.map((g) => g.id).filter((id) => !within || around(id).includes(within));
    const posts = new Set(ids.flatMap(ownPosts)).size;
    return { folders: ids.length, posts, at_most: 2 + Math.ceil(posts / 40), enough: ids.length > 1 || posts >= 8 };
  }

  return {
    list, change, size, view,
    tidy: (body) => tidying[body.action](body) ?? {},
    plans: () => ({ posts: state.tidy ? { state: state.tidy.state, reason: state.tidy.reason, within: state.tidy.within } : null, runbooks: null }),
    stop() {
      state.status.tidying = null;
      if (running()) Object.assign(state.tidy, { state: "failed", reason: "Stopped." });
    },
    // Where a loose post belongs: a top-level folder that has folders inside it holds no posts itself.
    placeFor(post, home) {
      const inner = beside(home).filter((g) => g.name === TREE.find((p) => p.key === topic(post)).name);
      return at(home) ? inner[0]?.id ?? home : null;
    },
  };
};
