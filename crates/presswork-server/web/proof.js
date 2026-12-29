"use strict";

const NAME_KEY = "presswork-proof-name";
const DRAFT_KEY = `presswork-proof-draft:${location.pathname}:`;
const SENT_KEY = "presswork-proof-sent";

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

function savedDraft(page) {
  try {
    return JSON.parse(sessionStorage.getItem(DRAFT_KEY + page)) ?? {};
  } catch {
    return {};
  }
}

function saveDraft(form) {
  const { page, text, x, y } = form.elements;
  const draft = { text: text.value, x: x.value, y: y.value };
  try {
    if (draft.text || draft.x) {
      sessionStorage.setItem(DRAFT_KEY + page.value, JSON.stringify(draft));
    } else {
      sessionStorage.removeItem(DRAFT_KEY + page.value);
    }
  } catch {
    return;
  }
}

// A comment that the server took has its page with the comments as the answer. The message about
// a problem has no pages, and then the draft stays.
function forgetSentDraft() {
  try {
    const sent = sessionStorage.getItem(SENT_KEY);
    sessionStorage.removeItem(SENT_KEY);
    if (sent && document.querySelector(".page")) {
      sessionStorage.removeItem(sent);
    }
  } catch {
    return;
  }
}

function noteSentDraft(page) {
  try {
    sessionStorage.setItem(SENT_KEY, DRAFT_KEY + page);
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

forgetSentDraft();

for (const page of document.querySelectorAll(".page")) {
  const sheet = page.querySelector(".sheet");
  const form = page.querySelector("form");
  const place = page.querySelector(".place");
  const chosen = page.querySelector(".chosen");
  form.elements.name.value ||= savedName();
  const select = (x, y) => {
    form.elements.x.value = x;
    form.elements.y.value = y;
    put(place, Number(x), Number(y));
    chosen.hidden = false;
  };
  const draft = savedDraft(form.elements.page.value);
  form.elements.text.value ||= draft.text ?? "";
  if (draft.x && draft.y) {
    select(draft.x, draft.y);
  }
  form.elements.text.addEventListener("input", () => saveDraft(form));
  sheet.classList.add("selectable");
  sheet.addEventListener("click", (event) => {
    if (event.target.closest("a")) {
      return;
    }
    const box = sheet.getBoundingClientRect();
    const x = Math.min(1, Math.max(0, (event.clientX - box.left) / box.width));
    const y = Math.min(1, Math.max(0, (event.clientY - box.top) / box.height));
    select(x.toFixed(4), y.toFixed(4));
    saveDraft(form);
    form.elements[form.elements.name.value ? "text" : "name"].focus();
  });
  chosen.querySelector("button").addEventListener("click", () => {
    form.elements.x.value = "";
    form.elements.y.value = "";
    place.hidden = true;
    chosen.hidden = true;
    saveDraft(form);
  });
  form.addEventListener("submit", () => {
    saveName(form.elements.name.value);
    noteSentDraft(form.elements.page.value);
  });
}
