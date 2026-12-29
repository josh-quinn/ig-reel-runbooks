// Saved videos that have no runbook yet, and the run that makes them. Uses the helpers of app.js.
"use strict";

// Measured on real reels of up to a minute. Longer ones take longer to transcribe.
const MINUTES_EACH = 0.5;
const DOLLARS_EACH = 0.002;

const UNMADE = {
  waiting: ["Waiting", "schedule", "Saved videos without a runbook. Select some, or press Make runbooks for the newest.", "Every saved video has a runbook."],
  unavailable: ["Unavailable", "block", "Instagram shows these only to people who are logged in. Some come back, so you can try them again.", "Videos that Instagram shows only to people who are logged in are listed here."],
  skipped: ["Skipped", "fast_forward", "No speech and no text on screen, so there is nothing to write a runbook from.", "Videos with no speech and no text on screen are listed here."],
};
// Whether the list on screen holds videos without a runbook, inside the Runbooks section.
const unmade = () => runbooks() && Object.hasOwn(UNMADE, state.group);

const dollars = (reels) => (reels * DOLLARS_EACH < 0.01 ? "less than $0.01" : `about $${(reels * DOLLARS_EACH).toFixed(2)}`);
const minutes = (reels) => plural(Math.ceil(reels * MINUTES_EACH), "minute");

// What the run says about one video: its step, its place in line or why it failed.
function progressOf(id) {
  const { queue, step, failed } = state.ai.making;
  if (queue[0] === id) return { text: step || "Starting", now: true };
  if (queue.includes(id)) return { text: `Next in line${queue.indexOf(id) > 1 ? `, after ${queue.indexOf(id)} others` : ""}` };
  return failed[id] ? { text: `Not made: ${failed[id]}`, failed: true } : null;
}

function reelRow(post) {
  const progress = progressOf(post.id);
  const text = post.caption.replace(/\s+/g, " ").trim();
  const rest = text.startsWith(titleOf(post)) ? text.slice(titleOf(post).length).replace(/^[.\s]+/, "") : text;
  return item(post, "runbook", picture(post),
    h("div", { className: "about" },
      titleButton(post),
      progress ? h("p", { className: `summary ${progress.failed ? "error" : progress.now ? "progress" : ""}`, title: progress.text }, progress.now && h("span", { className: "spinner" }), progress.text)
        : h("p", { className: "summary" }, rest)),
    h("div", { className: "when" }, h("span", {}, by(post)), h("span", { className: "date" }, savedOn(post)), post.duration > 0 && h("span", { className: "date" }, length(post.duration))));
}

function unmadeHeading() {
  const [name, , text] = UNMADE[state.group];
  const { ended, used, queue } = state.ai.making;
  return h("div", { className: "heading unmade" },
    h("h2", {}, name, h("span", { className: "muted" }, plural(state.posts.length, "video"))),
    h("p", { className: "muted" }, text),
    ended && h("p", { className: "error", role: "status" }, ended),
    used && h("div", { className: "last-run" }, h("p", { className: "used" }, queue.length ? "This run so far:" : "The last run:"), usedLine(used)));
}

function unmadeNav() {
  const counts = state.totals.unmade ?? {};
  return [h("h2", { className: "label" }, "Not made yet"), ...Object.entries(UNMADE).map(([key, [name, symbol]]) => navButton(key, name, symbol, counts[key] ?? 0))];
}

function drawMaking() {
  const { queue, made, failed } = state.ai.making;
  const done = made.length + Object.keys(failed).length;
  draw($("#making"), queue.length > 0 && h("div", {}, h("span", { className: "spinner" }),
    h("span", { role: "status" }, `Making ${done + 1} of ${done + queue.length}`),
    h("button", { className: "soft", title: "Stop making runbooks", onclick: stopMaking }, "Stop")));
}

// Called with each new state of the AI. Says when a run is over and brings in what it has made.
async function followMaking(before, now) {
  drawMaking();
  const counts = (m) => JSON.stringify([m.made, m.failed]);
  if (counts(before) !== counts(now) && runbooks()) await load();
  else if (unmade() && !state.reading && JSON.stringify(before) !== JSON.stringify(now)) render();
  if (!before.queue.length || now.queue.length) return;
  const failed = Object.keys(now.failed).length;
  if (now.ended) say(now.ended);
  else if (now.made.length || failed) say([now.made.length && `Made ${plural(now.made.length, "runbook")}.`, failed && `${plural(failed, "video")} could not be made. The reason is in the Not made yet lists.`].filter(Boolean).join(" "));
}

async function stopMaking() {
  await api("/api/make/stop", {}).catch(fail);
  await loadAi();
  say("Stopped. Finished runbooks are kept, and the rest wait in Waiting.");
}

// The row in a post's panel: opens its runbook, makes one or shows how far that is.
function runbookSection(post, title, status) {
  const button = (strong, text, props) => h("button", { className: "has-runbook", ...props }, icon("menu_book"), h("span", {}, h("strong", {}, strong), text), icon("chevron_right"));
  if (title) return h("section", {}, button("Open its runbook", title, { title, onclick: () => openRunbook(post.id) }));
  if (post.kind !== "video") return null;
  if (status === "skipped") return h("section", {}, h("p", { className: "muted" }, "No runbook: this video has no speech and no text on screen. The Runbook prompt below writes one from the caption and the comments."));
  const progress = progressOf(post.id);
  return h("section", {},
    progress && !progress.failed ? h("div", { className: "result running", role: "status" }, `Making its runbook. ${progress.text}.`, h("button", { onclick: stopMaking }, "Stop"))
    : button(progress || status === "unavailable" ? "Try to make its runbook again" : "Make a runbook", `About ${minutes(1)} and ${dollars(1)}, by your own Claude account`, { onclick: () => makeRunbooks([post.id], true) }),
    progress?.failed && h("p", { className: "error", role: "alert" }, progress.text));
}

// Without posts it offers the newest that wait. `now` skips the question when there is nothing to tell.
async function makeRunbooks(posts, now = false) {
  let answer;
  try {
    const { failed, queue } = state.ai.making;
    const waiting = posts ?? (await api("/api/unmade?which=waiting")).map((p) => p.id).filter((id) => !(id in failed) && !queue.includes(id));
    const { plan, missing } = await api("/api/make/plan", { posts: waiting });
    if (missing.length) answer = await tellMissing(missing);
    else if (now && plan.reels.length) answer = plan.reels;
    else answer = await askToMake(plan, !posts);
    if (!answer?.length) return;
    await api("/api/make", { posts: answer });
    clearSelection();
    await loadAi();
  } catch (error) {
    fail(error);
  }
}

function askToMake({ reels, made, skipped, others }, choose) {
  const left = [
    made && `${made} ${made === 1 ? "has" : "have"} a runbook already.`,
    skipped && `${skipped} ${skipped === 1 ? "has" : "have"} no speech and no text on screen.`,
    others.length && `${others.length === 1 ? "1 photo or carousel is" : `${others.length} photos and carousels are`} left out: only videos can be transcribed.`,
  ].filter(Boolean);
  return modal("", (close) => {
    const facts = h("ul", { className: "facts" });
    const start = h("button", { className: "primary", onclick: () => close(chosen) });
    const sizes = [5, 10, 20].filter((n, i, all) => i === 0 || reels.length > all[i - 1]);
    let chosen = [];
    const fact = (symbol, text) => h("li", {}, icon(symbol), h("span", {}, text));
    const pick = (ids) => {
      chosen = ids;
      start.disabled = !ids.length;
      start.textContent = ids.length ? `Make ${plural(ids.length, "runbook")}` : "Make runbooks";
      facts.replaceChildren(...(ids.length ? [
        fact("schedule", `About ${minutes(ids.length)}. Downloads are spaced out, so that Instagram is not rushed.`),
        fact("auto_awesome", `Costs ${dollars(ids.length)} on your own Claude account. It gets the caption, the transcript and the text on screen.`),
        fact("check", "You can go on using the app. Each runbook appears when it is finished."),
      ] : [fact("check", choose ? "Every saved video has a runbook." : "There is nothing to make here.")]),
      ...left.map((text) => fact("close", text)));
      for (const [i, b] of [...sizeButtons.children].entries()) b.ariaPressed = String(Math.min(sizes[i], reels.length) === ids.length);
    };
    const sizeButtons = h("div", { className: "presets", role: "group", ariaLabel: "How many" }, ...sizes.map((n) =>
      h("button", { type: "button", className: "soft", onclick: () => pick(reels.slice(0, n)) }, `Newest ${Math.min(n, reels.length)}`)));
    pick(choose ? reels.slice(0, 5) : reels);
    return [dialogHead("Make runbooks", choose && reels.length ? `${plural(reels.length, "saved video")} without a runbook. This starts with the newest.` : "", close, "menu_book"),
      h("div", { className: "dialog-body" }, ...[choose && sizes.length > 1 && sizeButtons].filter(Boolean), h("div", { role: "status" }, facts)),
      dialogFoot(others.length > 0 && h("button", {
        className: "soft", title: "Writes from the caption and the comments, one request to Claude for each. The answer is in the post's panel.",
        onclick: ({ target }) => {
          target.disabled = true;
          target.textContent = "Runbook prompt started";
          ask(others, "Runbook", "");
        },
      }, `Use the Runbook prompt for ${others.length === 1 ? "the other" : `the other ${others.length}`}`),
        h("button", { className: "soft", onclick: () => close() }, "Cancel"), start)];
  });
}

function tellMissing(missing) {
  return modal("", (close) => [
    dialogHead(`Install ${missing.map((m) => m.name).join(" and ")} first`, "Making runbooks needs it. Nothing was downloaded. Reading runbooks works without it.", close, "construction"),
    h("div", { className: "dialog-body" }, ...missing.map((m) => h("div", { className: "code" }, h("pre", {}, m.install), copyButton(() => m.install, m.name)))),
    dialogFoot(h("button", { className: "primary", onclick: () => close() }, "Close"))]);
}
