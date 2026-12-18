// Shared filter logic: every given criterion must match. Newest saved first.
function filterNotes(notes, q) {
  const terms = (q.text || "").toLowerCase().split(/\s+/).filter(Boolean);
  return notes.filter((n) =>
    terms.every((t) => n.search.includes(t)) &&
    (!q.area || n.area === q.area) &&
    (!q.type || n.type === q.type) &&
    (!q.creator || n.author === q.creator) &&
    (!q.topic || n.topics.includes(q.topic)) &&
    (!q.tag || n.tags.includes(q.tag)) &&
    (!q.from || n.saved_date >= q.from) &&
    (!q.to || n.saved_date <= q.to))
    .sort((a, b) => (b.saved_date || "").localeCompare(a.saved_date || ""));
}
if (typeof module !== "undefined") module.exports = { filterNotes };
