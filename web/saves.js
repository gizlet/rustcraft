// Emscripten JS library. Each SDK write replaces the game's entire save tree in
// one key. Native player, world and LZ4 column formats stay byte-for-byte intact.
addToLibrary({
  $RustcraftSaves__deps: ["$FS"],
  $RustcraftSaves: {
    key: "io.gizlet.rustcraft.saves.v1",
    limit: 2_000_000, // gizlet-input host.js MAX_SAVES, including keys
    ready: false,
    accepted: null,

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
    available() {
      let room = this.limit - this.key.length;
      const storage = globalThis.gizletInput.storage;
      for (const key of storage.keys()) {
        if (key !== this.key) room -= key.length + (storage.getItem(key) || "").length;
      }
      return room;
    },
    snapshot() {
      const files = [];
      const room = this.available();
      let size = 15; // "RC1 " + 8 hex + newline + JSON brackets
      const walk = (dir) => {
        for (const name of FS.readdir(dir).sort()) {
          if (name === "." || name === "..") continue;
          const path = dir + "/" + name;
          const stat = FS.lstat(path);
          if (FS.isDir(stat.mode)) { walk(path); continue; }
          const rel = path.slice("/save/".length);
          if (!FS.isFile(stat.mode) || !this.validPath(rel)) this.fail(1, "Unexpected save file");
          size += (files.length ? 1 : 0) + 7 + rel.length + 4 * Math.ceil(stat.size / 3);
          if (size > room) this.fail(2, "The save exceeds the player storage limit");
          files.push([rel, this.base64(FS.readFile(path))]);
        }
      };
      walk("/save");
      if (size > room) this.fail(2, "The save exceeds the player storage limit");
      const body = JSON.stringify(files);
      return "RC1 " + this.checksum(body) + "\n" + body;
    },
    decode(value) {
      if (value === null) return [];
      if (typeof value !== "string" || value.length > this.limit - this.key.length || !/^RC1 [0-9a-f]{8}\n/.test(value)) this.fail(1, "Invalid save envelope");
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
          seen.add(path);
          const binary = atob(data);
          if (btoa(binary) !== data) this.fail(1, "Invalid base64 in save");
          return [path, Uint8Array.from(binary, char => char.charCodeAt(0))];
        });
      } catch { this.fail(1, "Invalid save manifest or file encoding"); }
    },
    install(value) {
      const files = this.decode(value); // validate every entry before installing any
      const clear = dir => {
        for (const name of FS.readdir(dir)) {
          if (name === "." || name === "..") continue;
          const path = dir + "/" + name;
          if (FS.isDir(FS.lstat(path).mode)) { clear(path); FS.rmdir(path); }
          else FS.unlink(path);
        }
      };
      FS.mkdirTree("/save");
      clear("/save");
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
        const value = input.storage.getItem(this.key);
        this.install(value);
        this.accepted = value;
        this.ready = true;
        return 0;
      } catch (error) { return this.failure(error); }
    },
    submit() {
      try {
        if (!this.ready) this.fail(5, "Browser saves are unavailable until reload");
        const input = globalThis.gizletInput;
        if (!input.hosted && input.storage.getItem(this.key) !== this.accepted) this.fail(4, "Browser save was changed by another tab");
        const next = this.snapshot();
        input.storage.setItem(this.key, next);
        // Standalone SDK reads normally see the backing store and detect a dropped
        // write. If even reads are blocked, its fallback map lives for this session.
        // The hosted SDK posts to the parent and exposes no storage acknowledgement.
        if (!input.hosted && input.storage.getItem(this.key) !== next) this.fail(3, "Browser storage did not keep the save");
        this.accepted = next;
        return 0;
      } catch (error) { return this.failure(error); }
    },
    rollback() {
      if (!this.ready) return 5;
      try { this.install(this.accepted); return 0; }
      catch (error) { this.ready = false; this.failure(error); return 5; }
    },
  },
  rc_restore_save__deps: ["$RustcraftSaves"],
  rc_restore_save() { return RustcraftSaves.restore(); },
  rc_submit_save__deps: ["$RustcraftSaves"],
  rc_submit_save() { return RustcraftSaves.submit(); },
  rc_roll_back_save__deps: ["$RustcraftSaves"],
  rc_roll_back_save() { return RustcraftSaves.rollback(); },
});
