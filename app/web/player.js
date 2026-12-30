// Plays the video or the carousel of an open post in the place of its picture. The app passes the files on from Instagram and keeps
// none. A post that it cannot get plays in Instagram's own player.
"use strict";

const INSTAGRAM = "https://www.instagram.com";
const onInstagram = (post) => post.url.startsWith(`${INSTAGRAM}/`);
const PLAYS = { video: ["Play video", "play_arrow"], carousel: ["Swipe through", "view_carousel"] };

// Asks the app to get the posts on screen and the next screenful ready, so that a press starts at once. The open post and the one
// under the pointer come first. It waits until the owner rests, so that scrolling past posts asks nothing of Instagram.
function getReady(pointed) {
  clearTimeout(getReady.timer);
  getReady.timer = setTimeout(() => {
    if (!state.ai?.media_ahead) return;
    const main = page.getBoundingClientRect();
    const seen = [...document.querySelectorAll("main article[data-id], main .source[data-id]")].filter((one) => {
      const { top, bottom } = one.getBoundingClientRect();
      return bottom > main.top && top < main.bottom + main.height;
    }).map((one) => Number(one.dataset.id));
    const posts = [...new Set([state.detail?.post.id, pointed, ...seen])].filter(Boolean);
    if (String(posts) === getReady.last) return;
    getReady.last = String(posts);
    api("/api/ahead", { posts }).catch(() => {}); // pressing play tells what is wrong
  }, pointed ? 80 : 300);
}

const page = document.querySelector("main"); // app.js, which has the short form, comes later
page.addEventListener("scroll", () => getReady());
page.addEventListener("pointerover", (e) => {
  const one = e.target.closest("article[data-id], .source[data-id]");
  if (one) getReady(Number(one.dataset.id));
});

// A video that is gone from the panel would go on loading, and hold one of the browser's few connections.
new MutationObserver((changes) => {
  for (const { removedNodes } of changes) for (const node of removedNodes) {
    if (node.isConnected) continue;
    for (const video of node.querySelectorAll?.("video") ?? []) {
      video.removeAttribute("src");
      video.load();
    }
  }
}).observe(document.querySelector("aside"), { childList: true, subtree: true });

// Picture of an open post. A press plays the post in the same place.
function stage(post) {
  const frame = picture(post);
  const [text, symbol] = PLAYS[post.kind] ?? [];
  if (!text || !onInstagram(post)) return frame;
  frame.append(h("button", { className: "play", onclick: () => play(post, frame) }, icon(symbol), text));
  getReady();
  return frame;
}

const part = (post, slide, name) => `/media/${post.id}/${slide}/${name}`;

function film(post, slide, preload) {
  const poster = slide || !post.has_picture ? part(post, slide, "picture") : `/picture/${post.shortcode}`;
  return h("video", { src: part(post, slide, "film"), poster, preload, controls: true, playsInline: true, "aria-label": `Video by ${by(post)}` });
}

async function play(post, frame) {
  const button = frame.querySelector(".play");
  button.disabled = true;
  button.lastChild.data = "Loading";
  frame.dataset.playing = post.id;
  const slides = await api(`/api/media/${post.id}`).then((found) => found.slides, () => null);
  if (!frame.isConnected) return;
  if (!slides) return playOnInstagram(post, frame);
  const show = slides.map((slide, i) => slide.video ? film(post, i, i ? "none" : "auto")
    : h("img", { src: part(post, i, "picture"), alt: `Picture ${i + 1} of ${slides.length} by ${by(post)}`, loading: "lazy", draggable: false }));
  frame.classList.add("playing");
  frame.replaceChildren(...(show.length > 1 ? strip(show) : show));
  for (const one of show) one.addEventListener("error", () => frame.isConnected && playOnInstagram(post, frame));
  (show.length > 1 ? frame.querySelector(".strip") : show[0]).focus({ preventScroll: true });
  // A browser that wants another press shows its own play button.
  if (slides[0].video) show[0].play().catch(() => {});
}

// Pictures and videos side by side. The browser does the swiping.
function strip(show) {
  const at = () => Math.round(track.scrollLeft / track.clientWidth);
  const go = (step) => track.scrollTo({ left: (at() + step) * track.clientWidth, behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  const arrow = (name, step) => h("button", { className: `arrow ${name.toLowerCase()}`, "aria-label": name, onclick: () => go(step) }, icon("chevron_right"));
  const [back, on, count] = [arrow("Previous", -1), arrow("Next", 1), h("span", { className: "badge", role: "status" })];
  const tell = () => {
    count.textContent = `${at() + 1} / ${show.length}`;
    [back.disabled, on.disabled] = [at() <= 0, at() >= show.length - 1];
    show.forEach((one, i) => i !== at() && one.pause?.());
  };
  const track = h("div", { className: "strip", tabIndex: 0, role: "group", "aria-label": "Pictures and videos of this post", onscroll: tell, onkeydown: (e) => {
    const step = e.target === track && { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    go(step);
  } }, ...show);
  count.textContent = `1 / ${show.length}`;
  back.disabled = true;
  return [track, back, on, count];
}

// For a post that Instagram does not give to the app.
function playOnInstagram(post, frame) {
  const player = h("div", { className: "player", "data-playing": post.id },
    h("div", { className: "player-bar" }, h("span", {}, "Instagram player"),
      h("button", { className: "soft", onclick: () => {
        const again = stage(post);
        player.replaceWith(again);
        again.querySelector(".play").focus();
      } }, "Show picture")),
    h("iframe", {
      title: `Post by ${by(post)} on Instagram`, allow: "autoplay; encrypted-media; fullscreen", referrerPolicy: "no-referrer",
      sandbox: "allow-scripts allow-same-origin allow-popups allow-popups-to-escape-sandbox",
      src: `${INSTAGRAM}/p/${encodeURIComponent(post.shortcode)}/embed/`,
    }));
  frame.replaceWith(player);
  player.querySelector("button").focus();
}

// The player tells how high its content is.
window.addEventListener("message", ({ origin, source, data }) => {
  const frame = $(".player iframe");
  if (origin !== INSTAGRAM || source !== frame?.contentWindow || typeof data !== "string") return;
  let height;
  try {
    height = Number(JSON.parse(data).details?.height);
  } catch {
    return;
  }
  if (height > 0) frame.style.height = `${Math.min(height, 1400)}px`;
});

// Draws a panel with the post at its top. A frame that is moved or replaced starts again, so while the post is playing only
// what is around the player changes.
function drawAround(aside, post, head, ...rest) {
  const player = aside.querySelector(`[data-playing="${post.id}"]`);
  if (!player) return draw(aside, head, h("div", { className: "panel-body" }, stage(post), ...rest));
  keepFocus(aside, () => {
    aside.firstElementChild.replaceWith(head);
    for (const other of [...player.parentNode.children]) if (other !== player) other.remove();
    player.after(...rest.filter(Boolean));
  });
}
