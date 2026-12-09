// node --test web/saves.test.mjs. Exercise the JS library without a browser window.
import assert from "node:assert/strict";
import * as fs from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import vm from "node:vm";

const source = fs.readFileSync(new URL("./saves.js", import.meta.url), "utf8");
function fixture(t, hosted = false, backing = new Map()) {
  const root = fs.mkdtempSync(join(tmpdir(), "rustcraft-saves-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const path = rel => join(root, rel);
  const adapter = {
    analyzePath: name => ({ exists: fs.existsSync(path(name)) }),
    mkdirTree: dir => fs.mkdirSync(path(dir), { recursive: true }),
    readdir: dir => [".", "..", ...fs.readdirSync(path(dir))],
    rmdir: dir => fs.rmdirSync(path(dir)),
    lstat: name => fs.lstatSync(path(name)),
    isDir: mode => (mode & 0o170000) === 0o040000,
    isFile: mode => (mode & 0o170000) === 0o100000,
    readFile: name => fs.readFileSync(path(name)),
    writeFile: (name, bytes) => fs.writeFileSync(path(name), bytes),
    unlink: name => fs.unlinkSync(path(name)),
  };
  const store = hosted ? new Map(backing) : backing;
  const storage = {
    getItem: key => store.get(key) ?? null,
    setItem(key, value) { store.set(key, value); backing.set(key, value); },
    removeItem(key) { store.delete(key); backing.delete(key); },
    keys: () => [...store.keys()],
  };
  let saves;
  vm.runInNewContext(source, {
    FS: adapter, gizletInput: { storage, hosted }, btoa, atob,
    addToLibrary(lib) { saves = lib.$RustcraftSaves; }, console: { warn() {} },
  });
  const write = (rel, data) => {
    const dest = "/save/" + rel;
    adapter.mkdirTree(dest.slice(0, dest.lastIndexOf("/")));
    adapter.writeFile(dest, data);
  };
  return { saves, store, storage, path, write };
}

const world = "worlds/123/";
const scope = "/save/worlds/123";
const column = "columns/-1.0/-3.1.col";

test("reloading restores metadata, settings, binary columns and their quarantine copies", t => {
  const { saves, path, write } = fixture(t, true);
  assert.equal(saves.restore(), 0);
  write("settings.txt", "lang zh\n");
  assert.equal(saves.submit("/save/settings.txt"), 0);
  write(world + "world.txt", "name 中文\nseed 42\n");
  write(world + "player.txt", "health 13\n");
  const binary = Buffer.from([0, 128, 19, 10, 255]);
  write(world + column, binary);
  write(world + column + ".damaged-45", "broken column");
  assert.equal(saves.submit(scope), 0);
  fs.rmSync(path("/save"), { recursive: true });
  assert.equal(saves.restore(), 0);
  assert.equal(fs.readFileSync(path("/save/settings.txt"), "utf8"), "lang zh\n");
  assert.equal(fs.readFileSync(path("/save/" + world + "world.txt"), "utf8"), "name 中文\nseed 42\n");
  assert.equal(fs.readFileSync(path("/save/" + world + "player.txt"), "utf8"), "health 13\n");
  assert.deepEqual(fs.readFileSync(path("/save/" + world + column)), binary);
  assert.equal(fs.readFileSync(path("/save/" + world + column + ".damaged-45"), "utf8"), "broken column");
  fs.rmSync(path("/save/" + world), { recursive: true });
  assert.equal(saves.submit(scope), 0);
  assert.equal(saves.restore(), 0);
  assert.ok(!fs.existsSync(path("/save/" + world)));
});

test("quota counts every key plus the exact encoded snapshot and retains the old batch for retry", t => {
  const { saves, store, path, write } = fixture(t, true);
  assert.equal(saves.restore(), 0);
  write(world + "world.txt", "world");
  assert.equal(saves.submit(scope), 0);
  const target = saves.target(scope);
  const previous = store.get(target.key);
  write(world + "player.txt", "player");
  write(world + column, Buffer.alloc(8193, 0xff));
  const needed = saves.snapshot(target).length + target.key.length;
  // One character over the host budget.
  store.set("x", "z".repeat(saves.limit - needed));
  assert.equal(saves.submit(scope), 2);
  assert.equal(store.get(target.key), previous);
  assert.equal(saves.rollback(scope), 0);
  assert.ok(!fs.existsSync(path("/save/" + world + "player.txt")));
  assert.ok(!fs.existsSync(path("/save/" + world + column)));
  // Retrying this complete batch at the exact limit succeeds.
  store.set("x", store.get("x").slice(1));
  write(world + "player.txt", "player");
  write(world + column, Buffer.alloc(8193, 0xff));
  assert.equal(saves.submit(scope), 0);
  assert.equal(store.get(target.key).length + target.key.length + 1 + store.get("x").length, saves.limit);
});

test("hosted sessions with stale SDK maps edit and delete only their selected world or settings", t => {
  const backing = new Map();
  const open = () => {
    const game = fixture(t, true, backing);
    assert.equal(game.saves.restore(), 0);
    return game;
  };
  const a = open();
  const b = open();
  const saveWorld = (game, id, bytes) => {
    game.write(`worlds/${id}/world.txt`, bytes);
    assert.equal(game.saves.submit(`/save/worlds/${id}`), 0);
  };
  const settings = (game, text) => {
    game.write("settings.txt", text);
    assert.equal(game.saves.submit("/save/settings.txt"), 0);
  };
  saveWorld(a, 100, "A");
  settings(a, "lang zh");
  saveWorld(b, 200, "B");
  const read = (game, path) => fs.readFileSync(game.path("/save/" + path), "utf8");
  const c = open();
  assert.equal(read(c, "worlds/100/world.txt"), "A");
  assert.equal(read(c, "worlds/200/world.txt"), "B");
  assert.equal(read(c, "settings.txt"), "lang zh");
  settings(b, "lang en");
  saveWorld(c, 100, "C");
  saveWorld(a, 100, "A2"); // last explicit save of this same world wins
  assert.equal(read(open(), "worlds/100/world.txt"), "A2");
  fs.rmSync(a.path("/save/worlds/100"), { recursive: true });
  assert.equal(a.saves.submit("/save/worlds/100"), 0);
  saveWorld(b, 200, "B2");
  const latest = open();
  assert.ok(!fs.existsSync(latest.path("/save/worlds/100")));
  assert.equal(read(latest, "worlds/200/world.txt"), "B2");
  assert.equal(read(latest, "settings.txt"), "lang en");
});

test("hosted snapshots cannot install files belonging to a different world key", t => {
  const { saves, store, write, path } = fixture(t, true);
  assert.equal(saves.restore(), 0);
  write(world + "world.txt", "original");
  assert.equal(saves.submit(scope), 0);
  store.set(saves.worldPrefix + "999", store.get(saves.target(scope).key));
  assert.equal(saves.restore(), 1);
  assert.equal(saves.submit(scope), 5);
  assert.equal(fs.readFileSync(path(scope + "/world.txt"), "utf8"), "original");
});

test("standalone detects readable quota failures and another tab's edit", t => {
  const { saves, store, storage, path, write } = fixture(t);
  assert.equal(saves.restore(), 0);
  write("settings.txt", "old");
  assert.equal(saves.submit(scope), 0);
  const previous = store.get(saves.key);
  const setItem = storage.setItem;
  storage.setItem = () => {}; // the guest SDK swallows a localStorage write error
  write("settings.txt", "new");
  assert.equal(saves.submit(scope), 3);
  assert.equal(saves.rollback(scope), 0);
  assert.equal(fs.readFileSync(path("/save/settings.txt"), "utf8"), "old");
  storage.setItem = setItem;
  assert.equal(store.get(saves.key), previous);
  store.set(saves.key, "another tab's save");
  assert.equal(saves.submit(scope), 4);
  assert.equal(store.get(saves.key), "another tab's save");
});

test("damaged or unsupported snapshots are rejected before installing even their first file", t => {
  const { saves, store, path, write } = fixture(t);
  assert.equal(saves.restore(), 0);
  write("settings.txt", "original");
  assert.equal(saves.submit(scope), 0);
  const sane = store.get(saves.key);
  const envelope = body => "RC1 " + saves.checksum(body) + "\n" + body;
  const good = ["settings.txt", btoa("replacement")];
  const manifests = [
    sane.replace("RC1", "RC2"), sane.slice(0, -2),
    envelope("{"), envelope("{}"), envelope(JSON.stringify([good, good])),
    envelope(JSON.stringify([good, ["worlds/1/player.txt", "!bad base64!"]])),
    ...["/outside", "../outside", "worlds/1/../../outside", "worlds/1\\world.txt", "dev.env"].map(
      name => envelope(JSON.stringify([good, [name, ""]]))),
  ];
  for (const broken of manifests) {
    store.set(saves.key, broken);
    assert.equal(saves.restore(), 1);
    assert.equal(saves.submit(scope), 5);
    assert.equal(store.get(saves.key), broken);
    assert.equal(fs.readFileSync(path("/save/settings.txt"), "utf8"), "original");
  }
});
