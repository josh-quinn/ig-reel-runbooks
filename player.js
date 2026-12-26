// Plays a post in Instagram's own player. Nothing is asked of Instagram before the owner presses the button.
"use strict";

const INSTAGRAM = "https://www.instagram.com";
const onInstagram = (post) => post.url.startsWith(`${INSTAGRAM}/`);
const PLAYS = { video: ["Play video", "play_arrow"], carousel: ["Swipe through", "view_carousel"] };

function stage(post) {
  const frame = picture(post);
  const [text, symbol] = PLAYS[post.kind] ?? [];
  if (text && onInstagram(post)) frame.append(h("button", { className: "play", title: "Loads from Instagram", onclick: () => play(post, frame) }, icon(symbol), text));
  return frame;
}

function play(post, frame) {
  const player = h("div", { className: "player", "data-post": post.id },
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
  const player = aside.querySelector(`.player[data-post="${post.id}"]`);
  if (!player) return draw(aside, head, h("div", { className: "panel-body" }, stage(post), ...rest));
  keepFocus(aside, () => {
    aside.firstElementChild.replaceWith(head);
    for (const other of [...player.parentNode.children]) if (other !== player) other.remove();
    player.after(...rest.filter(Boolean));
  });
}
