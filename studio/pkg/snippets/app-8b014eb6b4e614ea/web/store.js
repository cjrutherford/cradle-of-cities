// What the browser alone can do: keep files for longer than the page, and let
// the player choose one. `saves.rs` and `opened.rs` call this.

let base;

const done = request => new Promise((resolve, reject) => {
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
  // Another tab holds an older version open. There has only been one so far.
  request.onblocked = () => reject(new Error("another tab is in the way"));
});

// Resolves only once the browser has really kept it.
const written = work => new Promise((resolve, reject) => {
  work.oncomplete = () => resolve();
  work.onabort = () => reject(work.error ?? new Error("stopped"));
});

/** Every file kept so far, as [name, bytes, name, bytes, ...]. */
export async function load() {
  const request = indexedDB.open("jank-city-builder", 1);
  request.onupgradeneeded = () => request.result.createObjectStore("files");
  base = await done(request);
  const files = base.transaction("files").objectStore("files");
  const [names, all] = await Promise.all([done(files.getAllKeys()), done(files.getAll())]);
  return names.flatMap((name, i) => [name, all[i]]);
}

/** Keeps all of these files or, if one does not fit, none. */
export async function keep(files) {
  if (!base) throw new Error("this browser keeps nothing");
  const work = base.transaction("files", "readwrite");
  const end = written(work);
  for (let i = 0; i < files.length; i += 2) work.objectStore("files").put(files[i + 1], files[i]);
  await end;
}

export async function remove(name) {
  if (!base) return;
  const work = base.transaction("files", "readwrite");
  const end = written(work);
  work.objectStore("files").delete(name);
  await end;
}

/** The bytes of a file that the player chooses, or nothing. */
export async function pick(largest) {
  // Browsers ask for files only in answer to a tap, which a touch becomes
  // when the finger lifts.
  if (navigator.userActivation?.isActive === false) {
    await new Promise(go => addEventListener("pointerup", go, { once: true, capture: true }));
  }
  const input = document.createElement("input");
  // Any file, because phones grey out endings that they do not know.
  input.type = "file";
  const file = await new Promise(go => {
    input.onchange = () => go(input.files[0]);
    input.oncancel = () => go();
    input.click();
  });
  if (!file) return;
  if (file.size > largest) throw new Error("It is too large.");
  return new Uint8Array(await file.arrayBuffer());
}

/** The creator's own game that this page is for, if its `<meta name="game">` names one. */
export async function own() {
  const file = document.querySelector('meta[name="game"]')?.content;
  if (!file) return;
  const reply = await fetch(file);
  if (!reply.ok) throw new Error(`${file} is missing`);
  return new Uint8Array(await reply.arrayBuffer());
}

export function downloadTown(text) {
  const url = URL.createObjectURL(new Blob([text], { type: "application/octet-stream" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = "Cradle.town";
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}
