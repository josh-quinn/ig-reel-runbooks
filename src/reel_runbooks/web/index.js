const notes = JSON.parse(document.getElementById("notes").textContent);
const fields = ["text", "area", "topic", "type", "tag", "creator", "from", "to"];
const controls = Object.fromEntries(fields.map((f) => [f, document.getElementById(f)]));
const values = { area: (n) => [n.area], topic: (n) => n.topics, type: (n) => [n.type], tag: (n) => n.tags, creator: (n) => [n.author].filter(Boolean) };

for (const [field, pick] of Object.entries(values)) {
  const options = [...new Set(notes.flatMap(pick))].sort();
  for (const value of options) controls[field].add(new Option(value, value));
}

function el(tag, text, className) {
  const node = document.createElement(tag);
  if (text) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function openLightbox(src, opener) {
  const overlay = el("div", "", "lightbox");
  overlay.setAttribute("role", "dialog");
  overlay.setAttribute("aria-modal", "true");
  overlay.setAttribute("aria-label", "Enlarged thumbnail");
  const big = el("img");
  big.src = src;
  big.alt = "";
  const close = el("button", "\u2715", "lightbox-close");
  close.type = "button";
  close.setAttribute("aria-label", "Close");
  const onKey = (e) => { if (e.key === "Escape") done(); };
  function done() {
    overlay.remove();
    document.removeEventListener("keydown", onKey);
    opener.focus();
  }
  overlay.addEventListener("click", (e) => { if (e.target !== big) done(); });
  document.addEventListener("keydown", onKey);
  overlay.append(big, close);
  document.body.append(overlay);
  close.focus();
}
function render() {
  const query = Object.fromEntries(fields.map((f) => [f, controls[f].value]));
  const found = filterNotes(notes, query);
  const list = document.getElementById("results");
  list.replaceChildren(...found.map((n) => {
    const card = el("li", "", "card");
    const img = el("img");
    img.src = n.thumbnail;
    img.alt = "";
    const link = el("a", n.title);
    link.href = n.page;
    const chips = [n.area, n.type, ...n.topics, ...n.tags, n.saved_date, n.author && "@" + n.author].filter(Boolean).map((c) => el("span", c, "chip"));
    const body = el("div", "", "body");
    body.append(link, el("p", n.summary), el("div", "", "chips"));
    body.lastChild.append(...chips);
    const zoom = el("button", "", "zoom");
    zoom.type = "button";
    zoom.setAttribute("aria-label", "Enlarge thumbnail");
    zoom.append(img);
    zoom.addEventListener("click", () => openLightbox(n.thumbnail, zoom));
    card.append(zoom, body);
    return card;
  }));
  document.getElementById("count").textContent = `${found.length} of ${notes.length} notes`;
}

for (const control of Object.values(controls)) control.addEventListener("input", render);
render();
