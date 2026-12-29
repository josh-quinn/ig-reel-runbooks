// The guided tour. One card at a time, beside the one control it is about, with the rest of the page dimmed.
// The card follows from what the demo has done so far, never from a step counter, so a closed dialog, a stopped run or
// a break to look around always leads back to the right card.
"use strict";
{
  // The real dialog, with a prepared file in place of the file chooser.
  const explain = window.explainUpdate;
  window.explainUpdate = () => {
    const shown = explain();
    const dialog = document.querySelector("dialog");
    const count = window.DEMO.posts.length - mock.here.size;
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
  const { posts, folders, runbook } = window.DEMO;
  const started = mock.here.size;
  // The post that the tour asks about and makes a runbook of: the newest one that arrives with the upload.
  const star = folders.Code.find((id) => !mock.here.has(id) && runbook[id]);
  const seen = new Set();

  const CHAPTERS = [
    ["Add", "Add your saves", "Upload Instagram's own export. No login.", "bookmarks"],
    ["Organise", "Organise them", "Claude sorts loose posts and tidies your folders.", "folder_open"],
    ["Ask", "Ask about one", "Get a summary, a recipe or an answer.", "auto_awesome"],
    ["Make", "Make a runbook", "Turn a video into steps you can follow.", "menu_book"],
    ["Read", "Follow it", "Start with the first action.", "check"],
  ];

  const loose = () => [...mock.here.values()].filter((mine) => !mine.length).length;
  const count = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
  const confirmButton = () => $("dialog[open] .dialog-foot .primary:not(.tour *)");
  const folderRows = () => [...document.querySelectorAll("#groups .open")];

  // The card for this moment. `target` is what it points at; without `go` the card's main button presses the target,
  // `wait` shows a running step without a button, `next` marks a result as read, and `free` is a part of the page that
  // reacts too.
  function moment() {
    const dialog = $("dialog").open;
    if (!seen.has("welcome")) return { id: "welcome", go: "Start the tour", next: true };

    if (dialog && $("dialog .demo-file")) {
      return confirmButton()?.disabled !== false
        ? { id: "uploading", chapter: 0, title: "Reading the export", text: "Your saves and collections stay on this computer.", target: confirmButton, wait: true }
        : { id: "upload", chapter: 0, title: "Upload the two files", text: "The list shows how to get them from Instagram. For the demo they are ready.", target: confirmButton, go: "Upload" };
    }
    if (mock.here.size === started) {
      return { id: "update", chapter: 0, title: "Bring in your saved posts", text: `The demo starts with ${started} posts. Update adds the rest.`, target: () => $("#update .open"), go: "Update" };
    }
    if (!seen.has("added")) {
      return { id: "added", chapter: 0, title: `${mock.here.size - started} posts added`, text: `Your Instagram collections became folders. ${count(loose(), "post")} had none, so they wait in Unsorted.`,
        target: folderRows, go: "Next: sort them", next: true };
    }

    const { organising } = mock.status;
    if (organising) {
      return { id: "organising", chapter: 1, title: "Claude is reading the posts", text: `${organising.done} of ${organising.total} done.`, target: () => $("#organise"), wait: true };
    }
    if (mock.proposals.length) {
      return dialog
        ? { id: "apply", chapter: 1, title: "Check the suggestions", text: "Untick any you disagree with. Nothing has moved yet.", target: confirmButton, go: "Apply" }
        : { id: "review", chapter: 1, title: "The suggestions are ready", text: "Look at them before anything moves.", target: () => $("#suggestions .soft"), go: "Review" };
    }
    if (!mock.reviewed) {
      const unsorted = () => [...document.querySelectorAll("dialog .option")].find((option) => option.textContent.startsWith("File unsorted posts"));
      if (dialog && !unsorted()?.querySelector("input").checked) {
        return { id: "choose", chapter: 1, title: "Choose what to sort", text: "The loose posts go first. All folders come after that.", target: unsorted, go: "File unsorted posts" };
      }
      return dialog
        ? { id: "suggest", chapter: 1, title: "Ask for suggestions", text: "Claude picks from the folders you have.", target: confirmButton, go: "Ask Claude" }
        : { id: "organise", chapter: 1, title: `Sort ${count(loose(), "loose post")}`, text: "Claude reads each post and suggests a folder. Nothing moves until you agree.", target: () => $("#organise"), go: "Tidy folders" };
    }
    if (!seen.has("sorted")) {
      const left = loose();
      return { id: "sorted", chapter: 1, title: left ? `${count(left, "post")} still loose` : "Every post has a folder",
        text: left ? "You left them out, so they stay in Unsorted." : "Unsorted is empty. One Undo puts everything back.", target: folderRows, go: "Next: tidy the folders", next: true };
    }

    const plan = mock.tidy?.state;
    if (mock.status.tidying) {
      const { done, total } = mock.status.tidying;
      return { id: "planning", chapter: 1, title: "Claude is planning the folders", text: total ? `Sorting posts, ${done + 1} of ${total}.` : "It looks at the names and at some posts of each folder.", target: () => $("#suggestions .running"), wait: true };
    }
    if (plan === "ready" || plan === "failed") {
      if (plan === "ready" && state.review) {
        return { id: "tidy", chapter: 1, title: "Now and after, side by side", text: "Untick what should stay as it is. Double-click a new folder to rename it.", target: () => $(".review-foot .primary"), free: () => $(".review"), go: "Apply" };
      }
      return { id: "plan", chapter: 1, title: plan === "ready" ? "The new folders are ready" : "The plan is not finished", text: plan === "ready" ? "Nothing has moved yet." : "It continues where it stopped.", target: () => $("#suggestions .soft"), go: plan === "ready" ? "Review" : "Continue" };
    }
    if (!plan) {
      return dialog
        ? { id: "tidy-ask", chapter: 1, title: "Ask for a tidier tree", text: "Claude groups related folders and splits large ones. You can add a note.", target: confirmButton, go: "Ask Claude" }
        : { id: "tidy-open", chapter: 1, title: "Tidy all folders", text: "Some belong together, and Code holds two topics. Claude can plan a clearer tree.", target: () => $("#organise"), go: "Tidy folders" };
    }
    if (!seen.has("tidied")) {
      return { id: "tidied", chapter: 1, title: plan === "applied" ? "A tidier folder tree" : "Your folders stay as they are",
        text: plan === "applied" ? "Drag a folder to give it another place, or a post to move it. Undo takes it back." : "You can ask for a new plan at any time.", target: folderRows, go: "Next: ask about a post", next: true };
    }

    const made = mock.books.has(star);
    const row = () => $("aside .has-runbook");
    if (state.open !== star) {
      const chapter = seen.has("answered") ? 3 : 2;
      return { id: "open", chapter, title: "Open this post", text: "Its details open on the right.", target: () => $(`article[data-id="${star}"]`), go: "Open it" };
    }
    if (!seen.has("answered")) {
      if (mock.status.prompts.some(([id]) => id === star)) {
        return { id: "asking", chapter: 2, title: "Claude is reading the post", text: "The app asks your own Claude account. The demo has the answer ready.", target: () => $("aside .result.running"), wait: true };
      }
      return mock.results[star]?.length
        ? { id: "answered", chapter: 2, title: "The answer stays with the post", text: "Open the post again and it is still here.", target: () => $("aside details.result"), go: "Next: make a runbook", next: true }
        : { id: "ask", chapter: 2, title: "Ask for a summary", text: "One press. Claude reads the caption and the comments.",
          target: () => [...document.querySelectorAll("aside .presets button")].find((b) => b.textContent === "Summary"), go: "Summary" };
    }
    if (mock.making.queue.includes(star)) {
      return { id: "making", chapter: 3, title: "Writing the runbook", text: `${mock.making.step}. The app takes about a minute, the demo a few seconds.`, target: () => $("aside .result.running"), wait: true };
    }
    if (!made) {
      return { id: "make", chapter: 3, title: "Turn the video into steps", text: "The app listens to the video and reads the text on screen. Claude writes the runbook.", target: row, go: "Make a runbook" };
    }
    if (!state.reading) {
      // The panel shows the finished runbook a moment after it is made.
      return { id: "read", chapter: 3, title: "Your runbook is ready", text: "It is saved in Runbooks, next to its post.", target: () => row()?.textContent.includes("Open its runbook") && row(), go: "Open its runbook" };
    }
    if (!seen.has("follow")) {
      return { id: "follow", chapter: 4, title: "Start here", text: "Every runbook opens with one small first action, then the steps and how to check that it worked.", target: () => $("main .first-action"), go: "Finish", next: true };
    }
    return { id: "end" };
  }

  const ring = h("div", { className: "tour-ring" });
  const card = h("div", { className: "tour-card", tabIndex: -1, role: "dialog", ariaLabel: "Guided tour" });
  const layer = h("div", { className: "tour", popover: "manual" }, ring, card);
  const resume = h("button", { className: "primary tour-resume", onclick: start }, icon("play_arrow"), "Resume the tour");
  let now = {}, coming = {}, drawn = "", scrolled = "", pressed = 0, running = false;

  const arrow = () => icon("chevron_right");
  function press() {
    // A second press of the same card, such as a double click, must not reach the app.
    if (performance.now() - pressed < 600) return;
    pressed = performance.now();
    if (now.next) return seen.add(now.id);
    [now.target()].flat()[0]?.click();
  }

  function drawCard() {
    const { id, chapter, title, text, go, wait } = now;
    const leave = (label) => h("button", { className: "tour-leave", onclick: stop }, label);
    const main = go && h("button", { className: "primary", onclick: press }, go, arrow());
    if (id === "welcome") {
      card.replaceChildren(h("h2", {}, "Turn saved reels into runbooks"),
        h("p", {}, "A three minute tour of the real app, in this page only. The AI answers are prepared, and only Play video contacts Instagram."),
        h("ol", {}, ...CHAPTERS.map(([, name, line, symbol]) => h("li", {}, icon(symbol), h("span", {}, h("strong", {}, name), line)))),
        h("div", { className: "tour-foot" }, leave("Explore on my own"), main));
    } else if (id === "end") {
      const kept = new Set([...mock.here.values()].flat()).size;
      card.replaceChildren(h("h2", {}, "That is the whole app"),
        h("p", {}, `You added ${count(mock.here.size - started, "post")}, sorted them into ${count(kept, "folder")} and made a runbook. The app does the same with your own saves, on your own computer.`),
        h("div", { className: "tour-foot" }, h("button", { className: "tour-leave", onclick: () => location.reload() }, "Start again"),
          h("button", { className: "soft", onclick: () => { stop(); resume.remove(); } }, "Explore on my own"),
          h("a", { className: "primary", href: "https://github.com/josh-quinn/ig-reel-runbooks#readme" }, "Get the app", arrow())));
    } else {
      card.replaceChildren(
        h("div", { className: "tour-at" }, ...CHAPTERS.map((_, i) => h("i", { className: i < chapter ? "past" : i === chapter ? "here" : "" })), h("span", {}, `${CHAPTERS[chapter][0]}, ${chapter + 1} of ${CHAPTERS.length}`)),
        h("h2", {}, title), h("p", { role: "status" }, text),
        h("div", { className: "tour-foot" }, leave("Leave tour"), wait ? h("span", { className: "tour-wait" }, "Working") : main));
    }
    card.classList.toggle("wide", id === "welcome" || id === "end");
  }

  const EDGE = 12, GAP = 18;
  const within = (value, low, high) => Math.max(low, Math.min(value, high));

  // The box around everything the card points at, or nothing.
  function boxOf(found) {
    const rects = found.map((e) => e.getBoundingClientRect()).filter((r) => r.width);
    if (!rects.length) return null;
    const left = Math.min(...rects.map((r) => r.left)) - 6, top = Math.min(...rects.map((r) => r.top)) - 6;
    return { left, top, right: Math.max(...rects.map((r) => r.right)) + 6, bottom: Math.max(...rects.map((r) => r.bottom)) + 6 };
  }

  // Beside the target, on the first side with room. In a dialog the card stands clear of the dialog, so its text can be read.
  function place(box) {
    const { offsetWidth: w, offsetHeight: tall } = card;
    if (!box) return { side: "", left: (innerWidth - w) / 2, top: (innerHeight - tall) / 2 };
    const clear = $("dialog").open ? $("dialog").getBoundingClientRect() : box;
    const middle = within((box.top + box.bottom - tall) / 2, EDGE, innerHeight - tall - EDGE);
    const centre = within((box.left + box.right - w) / 2, EDGE, innerWidth - w - EDGE);
    const right = Math.max(clear.right, box.right) + GAP, left = Math.min(clear.left, box.left) - GAP - w;
    if (right + w + EDGE <= innerWidth) return { side: "right", left: right, top: middle };
    if (box.bottom + GAP + tall + EDGE <= innerHeight) return { side: "below", left: centre, top: box.bottom + GAP };
    if (left >= EDGE) return { side: "left", left, top: middle };
    return { side: "above", left: centre, top: Math.max(EDGE, box.top - GAP - tall) };
  }

  function follow() {
    if (!running) return;
    requestAnimationFrame(follow);
    const next = moment();
    const found = [next.target?.()].flat().filter((e) => e?.isConnected);
    // The app draws a moment after the demo's data changes. Until then the last card stays.
    if (next.target && !found.length && next.id !== now.id) return;
    // Some states last for one frame, such as a dialog that is being replaced. Those get no card.
    if (next.id !== coming.id) coming = { id: next.id, since: performance.now() };
    if (next.id !== now.id && now.id && performance.now() - coming.since < 120) return;
    now = next;

    // An open dialog makes the rest of the page inert, so the tour has to sit inside it.
    const host = $("dialog").open ? $("dialog") : document.body;
    const arrived = layer.parentElement !== host;
    if (arrived) host.append(layer);
    ring.classList.toggle("still", arrived);
    if (!layer.matches(":popover-open")) layer.showPopover();
    layer.classList.toggle("in-dialog", host !== document.body);

    const text = JSON.stringify([now.id, now.title, now.text]);
    if (text !== drawn) {
      const moved = JSON.parse(drawn || "[]")[0] !== now.id;
      drawn = text;
      drawCard();
      if (moved) {
        pressed = 0;
        (card.querySelector(".primary") ?? card).focus({ preventScroll: true });
      }
    }
    if (scrolled !== now.id && found.length) {
      scrolled = now.id;
      const { top, bottom } = found[0].getBoundingClientRect();
      if (top < 70 || bottom > innerHeight - 20) found[0].scrollIntoView({ block: "center" });
    }
    const box = boxOf(found), { side, left, top } = place(box);
    const at = box ?? { left: innerWidth / 2, top: innerHeight / 2, right: innerWidth / 2, bottom: innerHeight / 2 };
    Object.assign(ring.style, { left: `${at.left}px`, top: `${at.top}px`, width: `${at.right - at.left}px`, height: `${at.bottom - at.top}px` });
    ring.classList.toggle("none", !box);
    ring.classList.toggle("free", Boolean(now.free));
    Object.assign(card.style, { left: `${left}px`, top: `${top}px` });
    card.dataset.side = side;
    // The arrow points at the middle of the target, also when the card had to move along an edge.
    card.style.setProperty("--x", `${within((at.left + at.right) / 2 - left, 20, card.offsetWidth - 20)}px`);
    card.style.setProperty("--y", `${within((at.top + at.bottom) / 2 - top, 20, card.offsetHeight - 20)}px`);
  }

  // While the tour runs, only its card, its target and an open dialog react. Anything else makes the card nod.
  const allowed = (element) => card.contains(element) || $("dialog").contains(element) || (!now.next && [now.target?.(), now.free?.()].flat().some((e) => e?.contains?.(element)));
  function guard(event) {
    if (!running || allowed(event.target)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (event.type !== "click" || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    card.animate([{ scale: 1 }, { scale: 1.04 }, { scale: 1 }], 260);
  }
  for (const type of ["click", "dblclick", "contextmenu", "mousedown", "dragstart"]) addEventListener(type, guard, true);
  addEventListener("pointerdown", () => card.classList.remove("keys"), true);
  addEventListener("keydown", (event) => {
    card.classList.add("keys");
    if (!running || $("dialog").open) return;
    const shortcut = (event.metaKey || event.ctrlKey) && event.key !== "z";
    if (!shortcut && !["Tab", "Enter", " ", "ArrowUp", "ArrowDown", "PageUp", "PageDown"].includes(event.key)) {
      event.preventDefault();
      event.stopImmediatePropagation();
    }
  }, true);

  async function start() {
    resume.remove();
    // Someone who looked around may have left a search, a folder or the other section open.
    if (!state.reading || state.open !== star) await openSection("posts", { text: "", kind: "", group: "", open: state.section === "posts" ? state.open : null });
    Object.assign(document.documentElement.dataset, { tour: "on" });
    now = {}; drawn = ""; scrolled = ""; running = true;
    follow();
  }
  function stop() {
    running = false;
    delete document.documentElement.dataset.tour;
    layer.remove();
    if ($("dialog").open) $("dialog").close();
    document.body.append(resume);
  }
  start();
}
