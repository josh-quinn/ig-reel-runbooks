document.documentElement.classList.add("js");
const tabs = [...document.querySelectorAll('[role="tab"]')];

function select(tab, focus = false) {
  for (const t of tabs) {
    const on = t === tab;
    t.setAttribute("aria-selected", String(on));
    t.tabIndex = on ? 0 : -1;
    document.getElementById(t.getAttribute("aria-controls")).hidden = !on;
  }
  if (focus) tab.focus();
}

tabs.forEach((tab, i) => {
  tab.addEventListener("click", () => select(tab, true));
  tab.addEventListener("keydown", (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (step) select(tabs[(i + step + tabs.length) % tabs.length], true);
    if (e.key === "Home") select(tabs[0], true);
    if (e.key === "End") select(tabs[tabs.length - 1], true);
  });
});
if (tabs.length) select(tabs[0]);

document.getElementById("develop").addEventListener("click", async () => {
  const text = JSON.parse(document.getElementById("prompt").textContent);
  const status = document.getElementById("status");
  await copyText(text);
  status.textContent = "Prompt copied. Paste it into Claude.";
});
document.querySelectorAll("button.copy").forEach((b) => b.addEventListener("click", () => copyBlock(b)));
const thumb = document.querySelector("figure.thumb");
const play = thumb.querySelector(".thumb-play");
const closeVideo = thumb.querySelector(".thumb-close");
const dock = document.getElementById("dock");
const home = thumb.parentNode;
let frame = null;
play.addEventListener("click", () => {
  dock.append(thumb);
  document.body.classList.add("playing");
  frame = document.createElement("iframe");
  frame.src = play.dataset.embed;
  frame.title = "The saved reel";
  frame.allow = "autoplay; encrypted-media; fullscreen";
  frame.setAttribute("allowfullscreen", "");
  play.hidden = true;
  closeVideo.hidden = false;
  thumb.append(frame);
});
closeVideo.addEventListener("click", () => {
  frame.remove();
  frame = null;
  play.hidden = false;
  closeVideo.hidden = true;
  document.body.classList.remove("playing");
  home.append(thumb);
  play.focus();
});
