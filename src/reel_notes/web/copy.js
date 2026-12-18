async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const box = document.createElement("textarea");
    box.value = text;
    document.body.append(box);
    box.select();
    document.execCommand("copy");
    box.remove();
  }
}
async function copyBlock(button, resetMs = 1500) {
  await copyText(button.parentElement.querySelector("code").textContent);
  const tip = button.querySelector(".tip");
  tip.textContent = "Copied";
  setTimeout(() => { tip.textContent = ""; }, resetMs);
}
if (typeof module !== "undefined") module.exports = { copyText, copyBlock };
