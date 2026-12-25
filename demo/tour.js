// The guided tour: one card at a time, which moves on when the step is done. It also gives the demo its export file.
"use strict";
{
  // The real dialog, with a prepared file in place of the file chooser.
  const explain = window.explainUpdate;
  window.explainUpdate = () => {
    const shown = explain();
    const dialog = document.querySelector("dialog");
    const count = window.DEMO.posts.length - 5;
    dialog.querySelector("input[type=file]").replaceWith(h("div", { className: "demo-file" },
      icon("menu_book"), h("span", {}, h("strong", {}, "saved_posts.json and saved_collections.json"), h("span", {}, `Demo files, ${count} more saved posts`))));
    const send = dialog.querySelector(".primary");
    const upload = h("button", { className: "primary", onclick: async () => {
      upload.disabled = true;
      upload.textContent = "Uploading";
      await new Promise((done) => setTimeout(done, 1500));
      const got = await api("/api/import", {});
      dialog.close();
      say(`${got.read} posts read, ${got.new} new.`);
      await load();
    } }, "Upload");
    send.replaceWith(upload);
    return shown;
  };

  const mock = window.demo;
  const code = window.DEMO.folders.Code;
  const fresh = (id) => code.indexOf(id) > 4;
  const reading = () => state.section === "runbooks" && state.open;
  // Title, text, the control to point at, and when the step is done. Without the last one the visitor presses Start.
  const steps = [
    ["Your saved posts, on your computer", "This demo starts with 5 saved posts. It runs in this page only, and no AI runs: its answers are prepared. Only Play video contacts Instagram. The tour takes about 3 minutes."],
    ["Open a runbook", "A runbook is the how-to written from a video. Choose Runbooks at the top left, then open one.",
      () => state.section === "runbooks" ? "article" : "[data-section=runbooks]", reading],
    ["Add the rest of your saves", "Choose Posts, then press Update at the bottom left.",
      () => state.section === "runbooks" ? "[data-section=posts]" : "#update .open", () => $("dialog .demo-file")],
    ["Upload the export", "These are the steps a real user follows. Here the two files are ready, so press Upload. The demo adds the pictures; a real export has none.", () => "dialog .primary", () => mock.here.size > 5],
    ["Organise with AI", "Some of the new posts are in no folder. Press Organise with AI, then Suggest changes.",
      () => $("dialog").open ? "dialog .primary" : "#organise", () => mock.proposals.length],
    ["Check the suggestions", "Nothing moves until you say so. Untick what you disagree with, then apply the rest.", () => "dialog .primary", () => mock.reviewed],
    ["Make a runbook", "Open a Code post that has no runbook yet, then press Make a runbook. The one marked here will do.",
      () => $("dialog").open ? "dialog .primary" : fresh(state.open) ? "aside .has-runbook" : unmadeCard(), () => [...mock.books].some(fresh)],
    ["Read your new runbook", "Press Open its runbook.", () => "aside .has-runbook", () => reading() && fresh(state.open)],
    ["Ask AI about a post", "Choose Posts, open any post and press one of the AI prompts, such as Summary.",
      () => state.section === "runbooks" ? "[data-section=posts]" : state.open ? "aside .presets button" : "article",
      () => Object.values(mock.results).some((saved) => saved.length)],
    ["That is the tour", "Also try search, the type filters, the list view, dragging a post onto a folder, and undo. Install the app to use your own saves."],
  ];
  const unmadeCard = () => {
    const post = state.posts.find((p) => fresh(p.id) && !mock.books.has(p.id));
    return post ? `article[data-id="${post.id}"]` : "#groups button";
  };

  let at = 0, moving = false, marked = null;
  const card = h("div", { className: "tour", popover: "manual", role: "status" });
  function draw() {
    const [title, text, , done] = steps[at];
    const end = at === steps.length - 1;
    card.replaceChildren(
      h("p", { className: "tour-at" }, `Step ${at + 1} of ${steps.length}`), h("h2", {}, title), h("p", {}, text),
      h("div", { className: "tour-foot" },
        end ? h("button", { className: "soft", onclick: () => location.reload() }, "Start again") : h("button", { className: "soft", onclick: stop }, "End tour"),
        end ? h("a", { className: "primary", href: "https://github.com/josh-quinn/ig-reel-runbooks#readme" }, "Get the app")
          : h("button", { className: done ? "soft" : "primary", onclick: next }, done ? "Skip step" : "Start")));
  }
  function next() {
    at = Math.min(at + 1, steps.length - 1);
    moving = false;
    draw();
  }
  function stop() {
    clearInterval(timer);
    marked?.classList.remove("tour-target");
    card.remove();
  }
  function follow() {
    // An open dialog makes the rest of the page inert, so the card has to sit inside it.
    const host = $("dialog").open ? $("dialog") : document.body;
    if (card.parentElement !== host) host.append(card);
    if (!card.matches(":popover-open")) card.showPopover();
    const [, , target, done] = steps[at];
    const found = target ? $(target()) : null;
    if (found !== marked) {
      marked?.classList.remove("tour-target");
      found?.classList.add("tour-target");
      marked = found;
    }
    if (!moving && done?.()) {
      moving = true;
      setTimeout(next, 700);
    }
  }
  draw();
  const timer = setInterval(follow, 250);
}
