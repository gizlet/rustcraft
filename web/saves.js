// The hosted SDK loads its map once per frame. Put each world and the settings
// in independent keys so a stale frame can only replace the world it saved.
// Standalone SDK keys() cannot enumerate persisted entries after a reload, so
// standalone keeps one snapshot and checks for changes before replacing it.
addToLibrary({
  $RustcraftSaves__deps: ["$FS"],
  $RustcraftSaves: {
    key: "io.gizlet.rustcraft.saves.v1",
    worldPrefix: "io.gizlet.rustcraft.world.v1.",
    settingsKey: "io.gizlet.rustcraft.settings.v1",
    limit: 2_000_000, // gizlet-input host.js MAX_SAVES, including keys
    ready: false,
    accepted: null, // Map of SDK key to the last complete local snapshot

    fail(status, message) {
      throw Object.assign(new Error(message), { saveStatus: status });
    },
    failure(error) {
      console.warn("Rustcraft browser saves:", error.message);
      return error.saveStatus || 3;
    },
    validPath(path) {
      return typeof path === "string" && path.length <= 180 &&
        (path === "settings.txt" || /^worlds\/\d+(?:-\d+)?\/(?:world\.txt|player\.txt|columns\/-?\d+\.-?\d+\/-?\d+\.-?\d+\.col(?:\.damaged-\d+)?)$/.test(path));
    },
    // FNV-1a over the ASCII JSON payload catches accidental damage even if the
    // resulting JSON, paths and base64 are all individually valid.
    checksum(text) {
      let hash = 2166136261;
      for (let i = 0; i < text.length; i++) hash = Math.imul(hash ^ text.charCodeAt(i), 16777619);
      return (hash >>> 0).toString(16).padStart(8, "0");
    },
    base64(bytes) {
      let binary = "";
      for (let off = 0; off < bytes.length; off += 8192) binary += String.fromCharCode(...bytes.subarray(off, off + 8192));
      return btoa(binary);
    },
    target(scope) {
      if (!globalThis.gizletInput.hosted) return { key: this.key, path: "/save" };
      if (scope === "/save/settings.txt") return { key: this.settingsKey, path: scope };
      const id = /^\/save\/worlds\/(\d{1,39})$/.exec(scope)?.[1];
      if (!id) this.fail(1, "Unexpected save target");
      return { key: this.worldPrefix + id, path: scope };
    },
    available(targetKey) {
      let room = this.limit - targetKey.length;
      const storage = globalThis.gizletInput.storage;
      for (const key of storage.keys()) {
        if (key !== targetKey) room -= key.length + (storage.getItem(key) || "").length;
      }
      return room;
    },
    snapshot(target) {
      if (!FS.analyzePath(target.path).exists) return null; // explicit deletion
      const files = [];
      const room = this.available(target.key);
      let size = 15; // envelope header and JSON brackets
      const walk = path => {
        const stat = FS.lstat(path);
        if (FS.isDir(stat.mode)) {
          for (const name of FS.readdir(path).sort()) {
            if (name !== "." && name !== "..") walk(path + "/" + name);
          }
          return;
        }
        const rel = path.slice("/save/".length);
        if (!FS.isFile(stat.mode) || !this.validPath(rel)) this.fail(1, "Unexpected save file");
        size += (files.length ? 1 : 0) + 7 + rel.length + 4 * Math.ceil(stat.size / 3);
        if (size > room) this.fail(2, "The save exceeds the player storage limit");
        files.push([rel, this.base64(FS.readFile(path))]);
      };
      walk(target.path);
      if (size > room) this.fail(2, "The save exceeds the player storage limit");
      const body = JSON.stringify(files);
      return "RC1 " + this.checksum(body) + "\n" + body;
    },
    decode(value, target) {
      if (value === null) return [];
      if (typeof value !== "string" || value.length > this.limit - target.key.length || !/^RC1 [0-9a-f]{8}\n/.test(value)) this.fail(1, "Invalid save envelope");
      const body = value.slice(13);
      if (this.checksum(body) !== value.slice(4, 12)) this.fail(1, "Save checksum mismatch");
      const seen = new Set();
      try {
        const files = JSON.parse(body);
        if (!Array.isArray(files)) this.fail(1, "Invalid save manifest");
        return files.map(entry => {
          if (!Array.isArray(entry) || entry.length !== 2) this.fail(1, "Invalid save entry");
          const [path, data] = entry;
          if (!this.validPath(path) || seen.has(path) || typeof data !== "string") this.fail(1, "Invalid or duplicate save path");
          const absolute = "/save/" + path;
          if (absolute !== target.path && !absolute.startsWith(target.path + "/")) this.fail(1, "File outside its save key");
          seen.add(path);
          const binary = atob(data);
          if (btoa(binary) !== data) this.fail(1, "Invalid base64 in save");
          return [path, Uint8Array.from(binary, char => char.charCodeAt(0))];
        });
      } catch { this.fail(1, "Invalid save manifest or file encoding"); }
    },
    install(files, scope) {
      const remove = path => {
        if (FS.isDir(FS.lstat(path).mode)) {
          for (const name of FS.readdir(path)) {
            if (name !== "." && name !== "..") remove(path + "/" + name);
          }
          if (path !== "/save") FS.rmdir(path);
        } else FS.unlink(path);
      };
      FS.mkdirTree("/save");
      if (FS.analyzePath(scope).exists) remove(scope);
      for (const [rel, bytes] of files) {
        const path = "/save/" + rel;
        FS.mkdirTree(path.slice(0, path.lastIndexOf("/")));
        FS.writeFile(path, bytes);
      }
    },
    restore() {
      this.ready = false;
      try {
        const input = globalThis.gizletInput;
        const targets = [];
        if (input.hosted) {
          for (const key of input.storage.keys()) {
            if (key === this.settingsKey) targets.push(this.target("/save/settings.txt"));
            else if (key.startsWith(this.worldPrefix)) targets.push(this.target("/save/worlds/" + key.slice(this.worldPrefix.length)));
          }
        } else targets.push(this.target("/save"));
        const accepted = new Map();
        const files = [];
        for (const target of targets) {
          const value = input.storage.getItem(target.key);
          for (const entry of this.decode(value, target)) files.push(entry);
          accepted.set(target.key, value);
        }
        this.install(files, "/save"); // validation completed before any files change
        this.accepted = accepted;
        this.ready = true;
        return 0;
      } catch (error) { return this.failure(error); }
    },
    submit(scope) {
      try {
        if (!this.ready) this.fail(5, "Browser saves are unavailable until reload");
        const input = globalThis.gizletInput;
        const target = this.target(scope);
        const previous = this.accepted.get(target.key) ?? null;
        if (!input.hosted && input.storage.getItem(target.key) !== previous) this.fail(4, "Browser save was changed by another tab");
        const next = this.snapshot(target);
        if (next === null) input.storage.removeItem(target.key);
        else input.storage.setItem(target.key, next);
        // Standalone SDK reads normally see the backing store and detect a dropped
        // write. If even reads are blocked, its fallback map lives for this session.
        // The hosted SDK posts to the parent and exposes no storage acknowledgement.
        if (!input.hosted && input.storage.getItem(target.key) !== next) this.fail(3, "Browser storage did not keep the save");
        if (next === null) this.accepted.delete(target.key);
        else this.accepted.set(target.key, next);
        return 0;
      } catch (error) { return this.failure(error); }
    },
    rollback(scope) {
      if (!this.ready) return 5;
      try {
        const target = this.target(scope);
        this.install(this.decode(this.accepted.get(target.key) ?? null, target), target.path);
        return 0;
      }
      catch (error) { this.ready = false; this.failure(error); return 5; }
    },
  },
  rc_restore_save__deps: ["$RustcraftSaves"],
  rc_restore_save() { return RustcraftSaves.restore(); },
  rc_random_id(out) { globalThis.crypto.getRandomValues(HEAPU8.subarray(out, out + 16)); },
  rc_submit_save__deps: ["$RustcraftSaves", "$UTF8ToString"],
  rc_submit_save(ptr, len) { return RustcraftSaves.submit(UTF8ToString(ptr, len)); },
  rc_roll_back_save__deps: ["$RustcraftSaves", "$UTF8ToString"],
  rc_roll_back_save(ptr, len) { return RustcraftSaves.rollback(UTF8ToString(ptr, len)); },
});
