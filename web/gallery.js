"use strict";

// album.js contains public labels and an opaque build ID. Only numbered
// JPEGs and local assets are referenced, including when opened via file://.
const byId = (name) => document.getElementById(name);
const labels = (n) => String(n).padStart(3, "0");
const storageKey = "proofpress:1:" + album.gallery;
const grid = byId("grid");
const viewer = byId("viewer");
const note = byId("note");
const entries = new Map();
const rows = new Map();
let onlySelected = false;
let current;
let queue;
let pendingImport;

function exportData() {
  const photos = [...entries.values()].filter((p) => p.selected || p.note.trim());
  return { version: 1, gallery: album.gallery, photos };
}

function parseData(text) {
  const data = JSON.parse(text);
  if (data?.version !== 1 || data.gallery !== album.gallery) {
    throw new Error("Choose a JSON export from this exact gallery.");
  }
  if (!Array.isArray(data.photos) || data.photos.length > album.count) {
    throw new Error("Invalid list of photos.");
  }
  const found = new Map();
  for (const photo of data.photos) {
    const { id, selected, note } = photo || {};
    if (!Number.isInteger(id) || id < 1 || id > album.count || found.has(id) ||
        typeof selected !== "boolean" || typeof note !== "string" || note.length > 600 ||
        (!selected && !note.trim())) {
      throw new Error("Invalid proof number, selection or note.");
    }
    found.set(id, { id, selected, note });
  }
  return found;
}

function save() {
  try {
    localStorage.setItem(storageKey, JSON.stringify(exportData()));
    byId("storage").hidden = true;
  } catch {
    byId("storage").hidden = false;
  }
}

function load() {
  try {
    const stored = localStorage.getItem(storageKey);
    if (stored) return parseData(stored);
  } catch {
    byId("storage").hidden = false;
  }
  return new Map();
}

function pressed(button, value) {
  button.setAttribute("aria-pressed", String(value));
}

function describe(button, text) {
  button.title = text;
  button.setAttribute("aria-label", text);
}

function refreshRow(id) {
  const { selected, note } = entries.get(id);
  const { row, pick, comment, printed } = rows.get(id);
  const hasNote = Boolean(note.trim());
  row.hidden = onlySelected && !selected;
  row.classList.toggle("selected", selected);
  pressed(pick, selected);
  describe(pick, (selected ? "Deselect " : "Select ") + labels(id));
  comment.classList.toggle("has-note", hasNote);
  describe(comment, (hasNote ? "Edit note on " : "Add note to ") + labels(id));
  printed.textContent = note;
}

function refreshCount() {
  const count = [...entries.values()].filter((p) => p.selected).length;
  byId("count").textContent = count;
  const empty = onlySelected && !count;
  byId("empty").hidden = !empty;
  byId("print").disabled = empty;
  byId("status").textContent = count + " of " + album.count + " photos selected";
}

function makeRow(id) {
  const row = byId("photo").content.firstElementChild.cloneNode(true);
  const open = row.querySelector(".open");
  const pick = row.querySelector(".pick");
  const comment = row.querySelector(".comment");
  const printed = row.querySelector(".printed-note");
  const image = row.querySelector("img");
  const label = labels(id);
  row.querySelector(".number").textContent = label;
  image.src = "thumbs/" + label + ".jpg";
  image.alt = "Proof " + label;
  describe(open, "View photo " + label);
  open.addEventListener("click", () => openViewer(id));
  comment.addEventListener("click", () => openViewer(id, true));
  pick.addEventListener("click", () => {
    toggle(id);
    if (row.hidden) byId("picks").focus({ preventScroll: true });
  });
  rows.set(id, { row, pick, comment, printed, image });
  refreshRow(id);
  return row;
}

function filter(selected) {
  onlySelected = selected;
  pressed(byId("all"), !selected);
  pressed(byId("picks"), selected);
  for (const id of entries.keys()) refreshRow(id);
  refreshCount();
}

function density(compact) {
  grid.classList.toggle("compact", compact);
  pressed(byId("large"), !compact);
  pressed(byId("small"), compact);
}

function updateViewerActions() {
  const { selected } = entries.get(current);
  pressed(byId("choose"), selected);
  byId("choose").querySelector("span").textContent = selected ? "Selected" : "Select";
  byId("length").textContent = note.value.length + " / 600";
  byId("saved").textContent = byId("storage").hidden
    ? (selected || note.value.trim() ? "Saved in this browser" : "")
    : "Export before leaving";
}

function toggle(id) {
  const entry = entries.get(id);
  entry.selected = !entry.selected;
  save();
  refreshRow(id);
  refreshCount();
  if (viewer.open) updateViewerActions();
}

function showPhoto(id) {
  current = id;
  const label = labels(id);
  byId("view-title").textContent = "Photo " + label;
  byId("preview").src = "proofs/" + label + ".jpg";
  byId("preview").alt = "Proof " + label;
  note.value = entries.get(id).note;
  byId("prev").disabled = byId("next").disabled = queue.length < 2;
  updateViewerActions();
}

function openViewer(id, focusNote = false) {
  // Keep the browsing order fixed while the viewer is open, so removing a
  // selection never makes the photo or its note disappear mid-edit.
  queue = [...entries.keys()].filter((i) => !rows.get(i).row.hidden);
  showPhoto(id);
  viewer.showModal();
  if (focusNote) note.focus();
}

function step(delta) {
  showPhoto(queue[(queue.indexOf(current) + delta + queue.length) % queue.length]);
}

function asCsv(photos) {
  const lines = ["proof,selected,note"];
  for (const p of photos) {
    // Keep notes in a single spreadsheet cell and suppress formula prefixes.
    let safe = p.note.replace(/\r\n?|\n/g, " ");
    if (/^\s*[=+\-@＝＋－＠]/u.test(safe) || safe.startsWith("\t")) safe = "'" + safe;
    lines.push(["P" + labels(p.id), p.selected ? "yes" : "no", '"' + safe.replaceAll('"', '""') + '"'].join(","));
  }
  return "\ufeff" + lines.join("\r\n") + "\r\n";
}

function download(format) {
  const data = exportData();
  if (!data.photos.length) return;
  const csv = format === "csv";
  const body = csv ? asCsv(data.photos) : JSON.stringify(data, null, 2);
  const type = csv ? "text/csv;charset=utf-8" : "application/json";
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([body], { type }));
  link.download = "proofpress-" + album.gallery.slice(0, 8) + "." + format;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(link.href), 10000);
  byId("download-status").textContent = format.toUpperCase() + " download requested.";
}

function openExport() {
  const { photos } = exportData();
  const selections = photos.filter((p) => p.selected).length;
  const notes = photos.filter((p) => p.note.trim()).length;
  byId("summary").textContent = photos.length
    ? selections + " selected · " + notes + (notes === 1 ? " note" : " notes")
    : "Select a photo or leave a note to start an export.";
  byId("instructions").hidden = !photos.length;
  byId("json").disabled = byId("csv").disabled = !photos.length;
  byId("download-status").textContent = "";
  byId("transfer").showModal();
}

function prepareImport(next, message) {
  pendingImport = next;
  byId("confirm").hidden = !next;
  byId("message").textContent = message;
  byId("apply").textContent = next?.size ? "Replace choices" : "Clear all";
}

async function readImport() {
  const file = byId("file").files[0];
  byId("file").value = "";
  if (!file) return;
  try {
    if (file.size > 32 * 1024 * 1024) throw new Error("Choose a file of 32 MiB or less.");
    const next = parseData(await file.text());
    if (!next.size) throw new Error("There are no choices to load.");
    prepareImport(next, "Replace current feedback with feedback on " + next.size +
      (next.size === 1 ? " photo?" : " photos?"));
  } catch (error) {
    prepareImport(null, error instanceof SyntaxError ? "Choose a valid JSON file." : error.message);
  }
}

function confirmImport() {
  if (!pendingImport) return;
  for (const id of entries.keys()) {
    entries.set(id, pendingImport.get(id) || { id, selected: false, note: "" });
  }
  save();
  filter(false);
  prepareImport(null, "");
  byId("guide").close();
}

function visibleImages() {
  const images = [];
  for (const { row, image } of rows.values()) {
    if (!row.hidden) {
      image.loading = "eager";
      images.push(image);
    }
  }
  return images;
}

async function printSheet() {
  const button = byId("print");
  button.disabled = true;
  button.querySelector("span").textContent = "Preparing…";
  try {
    const images = visibleImages();
    for (let i = 0; i < images.length; i += 24) {
      await Promise.all(images.slice(i, i + 24).map((image) => image.decode()));
    }
    window.print();
  } catch {
    byId("message").textContent = "A thumbnail could not load. Check the gallery files before printing.";
    byId("guide").showModal();
  } finally {
    button.querySelector("span").textContent = "Print sheet";
    refreshCount();
  }
}

document.title = album.title + " · Proofpress";
byId("title").textContent = album.title;
byId("series").textContent = album.series;
byId("credit").textContent = album.credit || "";
byId("total").textContent = album.count;
const initial = load();
const fragment = document.createDocumentFragment();
for (let id = 1; id <= album.count; id++) {
  entries.set(id, initial.get(id) || { id, selected: false, note: "" });
  fragment.append(makeRow(id));
}
grid.append(fragment);
refreshCount();

byId("all").onclick = byId("show-all").onclick = () => filter(false);
byId("picks").onclick = () => filter(true);
byId("large").onclick = () => density(false);
byId("small").onclick = () => density(true);
byId("choose").onclick = () => toggle(current);
byId("prev").onclick = () => step(-1);
byId("next").onclick = () => step(1);
byId("export").onclick = openExport;
byId("json").onclick = () => download("json");
byId("csv").onclick = () => download("csv");
byId("print").onclick = printSheet;
window.addEventListener("beforeprint", visibleImages);
byId("help").onclick = () => {
  prepareImport(null, "");
  byId("guide").showModal();
};
byId("load").onclick = () => byId("file").click();
byId("file").onchange = readImport;
byId("clear").onclick = () => prepareImport(new Map(), "Remove every selection and note in this browser?");
byId("apply").onclick = confirmImport;
byId("cancel").onclick = () => prepareImport(null, "");
for (const button of document.querySelectorAll("[data-close]")) {
  button.onclick = () => button.closest("dialog").close();
}
viewer.addEventListener("close", () => {
  if (document.activeElement === document.body) byId("picks").focus({ preventScroll: true });
});
viewer.addEventListener("keydown", (event) => {
  if (event.target === note || event.altKey || event.ctrlKey || event.metaKey) return;
  switch (event.key.toLowerCase()) {
    case "arrowleft": step(-1); break;
    case "arrowright": step(1); break;
    case "s": toggle(current); break;
    default: return;
  }
  event.preventDefault();
});
note.addEventListener("input", () => {
  entries.get(current).note = note.value;
  save();
  refreshRow(current);
  updateViewerActions();
});
