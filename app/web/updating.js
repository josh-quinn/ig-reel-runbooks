// The row that fetches new saves from Instagram. Uses the helpers of app.js.
"use strict";

// Measured on a full export: a page of the saved list holds 21 posts and takes 6 seconds with its pauses.
const fullMinutes = () => plural(Math.max(1, Math.ceil((state.totals.total ?? 0) / 21 / 10)), "minute");

function ago(seconds) {
  const past = Math.max(0, Date.now() / 1000 - seconds);
  if (past < 60) return "now";
  const [size, unit] = [[86400, "d"], [3600, "h"], [60, "min"]].find(([size]) => past >= size);
  return `${Math.floor(past / size)} ${unit} ago`;
}
const when = (seconds) => (seconds ? new Date(seconds * 1000).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" }) : "never");

function drawUpdating() {
  const { updating, updated } = state.ai;
  if (runbooks()) return draw($("#update"));
  if (updating.running) {
    return draw($("#update"), h("div", { className: "run" }, h("span", { className: "spinner" }),
      h("span", { role: "status", title: updating.step }, updating.step || "Starting", h("span", { className: "muted" }, updating.found ? `${updating.found} new so far` : "Nothing new so far")),
      h("button", { className: "soft", title: "Stop the update", onclick: stopUpdate }, "Stop")));
  }
  draw($("#update"),
    updating.ended && h("div", { className: "ended", role: "alert" }, h("p", { className: "error" }, updating.ended),
      updating.login && h("p", { className: "muted" }, "Run this in a terminal, then update again:"),
      updating.login && h("code", { title: updating.login }, updating.login),
      updating.login && h("button", { className: "soft", title: updating.login, onclick: () => copy(updating.login) }, icon("content_copy"), "Copy command")),
    h("div", { className: "start" },
      h("button", { className: "open", title: `Fetch new saves from Instagram. Last update: ${when(updated?.any)}`, onclick: () => update(false) },
        icon("refresh"), h("span", { className: "name" }, "Update"), h("span", { className: "count" }, updated?.any ? ago(updated.any) : "")),
      h("button", { className: "icon", ariaLabel: "More ways to update", title: "More ways to update", onclick: (e) => updateMenu(e.currentTarget) }, icon("more_horiz"))));
}

function updateMenu(anchor) {
  const last = state.ai.updated?.full;
  const box = popover(anchor, "menu ways", "More ways to update",
    h("button", { onclick: () => { box.hidePopover(); update(true); } }, icon("refresh"), `Check everything, about ${fullMinutes()}`),
    h("p", { className: "muted" }, `Update stops at the first saves it knows. This reads all of them, and finds posts you swapped between collections. Last: ${when(last)}.`));
}

async function update(full) {
  if (state.ai.update_unavailable) return explainUpdate();
  await api("/api/update", { full }).catch(fail);
  await loadAi();
}

// Instagram's own download needs no program. These are its menu names as Instagram's help page gives them.
const HELP = "https://help.instagram.com/181231772500920";
const link = (href, text) => h("a", { href, target: "_blank", rel: "noopener noreferrer" }, text);

function explainUpdate() {
  const files = h("input", { type: "file", accept: ".json,application/json", multiple: true, ariaLabel: "Export files" });
  const problem = h("p", { className: "error", role: "alert" });
  return modal("", (close) => [
    dialogHead("Add your saved posts", "Ask Instagram for your export, then choose its files here. The app does not log in to Instagram.", close, "refresh"),
    h("div", { className: "dialog-body" },
      h("ol", {},
        h("li", {}, "Open ", link("https://accountscenter.instagram.com/", "Accounts Center"), ", then ", h("b", {}, "Your information and permissions"), "."),
        h("li", {}, h("b", {}, "Export your information"), ", ", h("b", {}, "Create export"), ", pick your profile, ", h("b", {}, "Export to device"), "."),
        h("li", {}, "Choose your saved posts and collections, format ", h("b", {}, "JSON"), " and date range ", h("b", {}, "All time"), "."),
        h("li", {}, "Start the export. Instagram emails you when it is ready, which can take days. Download it soon: the link ends after 4 days."),
        h("li", {}, "Unzip it. In ", h("code", {}, "your_instagram_activity/saved"), " choose both ", h("code", {}, "saved_posts.json"), " and ", h("code", {}, "saved_collections.json"), ".")),
      h("p", {}, link(HELP, "Instagram's help page for the export")),
      files, problem,
      h("p", { className: "muted" }, `The export has no pictures. Have your own update program? Name it in update_command in ${state.ai.settings_file}.`)),
    dialogFoot(h("button", { className: "soft", onclick: () => close() }, "Cancel"),
      h("button", { className: "primary", onclick: () => importChosen(files.files, problem, close) }, "Import")),
  ]);
}

async function importChosen(files, problem, close) {
  const chosen = {};
  try {
    for (const file of files) {
      const part = ["posts", "collections"].find((part) => file.name.startsWith(`saved_${part}`));
      if (part) chosen[part] = JSON.parse(await file.text());
    }
    if (!chosen.posts) throw new Error("Choose saved_posts.json.");
    const done = await api("/api/import", chosen);
    close();
    say(`${plural(done.read, "post")} read, ${done.new} new.`);
    await load();
  } catch (error) {
    problem.textContent = error instanceof SyntaxError ? "That is not a JSON file. Ask Instagram for JSON, not HTML." : error.message;
  }
}

async function stopUpdate() {
  await api("/api/update/stop", {}).catch(fail);
  await loadAi();
}

// Called with each new state of the AI. Says when an update is over and shows what it added.
async function followUpdating(before, now) {
  drawUpdating();
  if (!before.running || now.running || now.ended) return;
  if (!now.added) return say("Stopped. Nothing was changed.");
  const [posts, placed] = now.added;
  if (posts + placed) await load();
  say(posts + placed ? `${posts ? `Added ${plural(posts, "new post")}.` : "No new posts."}${placed ? ` ${placed} put into folders.` : ""}` : "Up to date. There is nothing new on Instagram.");
}
