// Keeps the save in the browser (IndexedDB). `localStorage` is too small for photos and records.
const STORE = "save";
const REVISION = "revision";
let opened;

function open() {
  opened ??= new Promise((done, fail) => {
    // The robot of a test must not change the save of the player.
    const name = document.body.dataset.test ? "leatherworking-test" : "leatherworking";
    const request = indexedDB.open(name, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE);
    request.onerror = () => fail(request.error);
    request.onsuccess = () => {
      const database = request.result;
      database.onclose = () => (opened = undefined);
      done(database);
    };
  });
  opened.catch(() => (opened = undefined));
  return opened;
}

/** Gives [revision, keys, values]. The revision is 0 when there is no save. */
export async function load_all() {
  // Asks the browser not to remove the save when the disk is full. The answer is not important.
  navigator.storage?.persist?.().catch(() => {});
  const store = (await open()).transaction(STORE).objectStore(STORE);
  const read = (request) =>
    new Promise((done, fail) => {
      request.onsuccess = () => done(request.result);
      request.onerror = () => fail(request.error);
    });
  const [keys, values] = await Promise.all([read(store.getAllKeys()), read(store.getAll())]);
  const at = keys.indexOf(REVISION);
  if (at < 0) return [0, keys, values];
  const [revision] = values.splice(at, 1);
  keys.splice(at, 1);
  return [revision, keys, values];
}

/**
 * Writes all changes, or none. Gives the new revision.
 * It fails when a different tab changed the save. Then the newer save stays.
 */
export async function write_changes(revision, clear, putKeys, putValues, deleteKeys) {
  const transaction = (await open()).transaction(STORE, "readwrite", { durability: "strict" });
  const store = transaction.objectStore(STORE);
  return new Promise((done, fail) => {
    let reason;
    transaction.oncomplete = () => done(revision + 1);
    transaction.onabort = () => fail(new Error(reason ?? transaction.error?.message ?? "stopped"));
    const current = store.get(REVISION);
    current.onsuccess = () => {
      if ((current.result ?? 0) !== revision) {
        reason = "The game is open in a different tab.";
        transaction.abort();
        return;
      }
      if (clear) store.clear();
      putKeys.forEach((key, i) => store.put(putValues[i], key));
      deleteKeys.forEach((key) => store.delete(key));
      store.put(revision + 1, REVISION);
    };
  });
}

/** Gives the player a text file. */
export function download_text(name, text) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([text], { type: "application/json" }));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}

/** The player selects a file. Gives its text, or undefined when the player selects no file. */
export function pick_text() {
  return new Promise((done, fail) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".json,application/json";
    input.oncancel = () => done(undefined);
    input.onchange = () => {
      const file = input.files[0];
      file ? file.text().then(done, fail) : done(undefined);
    };
    input.click();
  });
}
