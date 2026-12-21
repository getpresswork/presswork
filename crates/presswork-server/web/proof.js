"use strict";

const NAME_KEY = "presswork-proof-name";

function savedName() {
  try {
    return localStorage.getItem(NAME_KEY) ?? "";
  } catch {
    return "";
  }
}

function saveName(name) {
  try {
    localStorage.setItem(NAME_KEY, name);
  } catch {
    return;
  }
}

function put(mark, x, y) {
  mark.style.left = `${x * 100}%`;
  mark.style.top = `${y * 100}%`;
  mark.hidden = false;
}

for (const mark of document.querySelectorAll(".mark[data-x]")) {
  put(mark, Number(mark.dataset.x), Number(mark.dataset.y));
}

for (const page of document.querySelectorAll(".page")) {
  const sheet = page.querySelector(".sheet");
  const form = page.querySelector("form");
  const place = page.querySelector(".place");
  const chosen = page.querySelector(".chosen");
  form.elements.name.value ||= savedName();
  sheet.classList.add("selectable");
  sheet.addEventListener("click", (event) => {
    if (event.target.closest("a")) {
      return;
    }
    const box = sheet.getBoundingClientRect();
    const x = Math.min(1, Math.max(0, (event.clientX - box.left) / box.width));
    const y = Math.min(1, Math.max(0, (event.clientY - box.top) / box.height));
    form.elements.x.value = x.toFixed(4);
    form.elements.y.value = y.toFixed(4);
    put(place, x, y);
    chosen.hidden = false;
    form.elements[form.elements.name.value ? "text" : "name"].focus();
  });
  chosen.querySelector("button").addEventListener("click", () => {
    form.elements.x.value = "";
    form.elements.y.value = "";
    place.hidden = true;
    chosen.hidden = true;
  });
  form.addEventListener("submit", () => saveName(form.elements.name.value));
}
