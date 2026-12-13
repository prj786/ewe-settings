// The parity harness' JavaScript side: runs the OLD page's logic (src/lib/*.js
// of ewe Settings 0.27.1) on the cases tests/hypr_parity.rs sends on stdin and
// prints what it answered, one JSON object, on stdout.
//
//   node run.mjs <src/lib> < cases.json > results.json
//
// The modules are copied into a throwaway folder with their imports pointed
// at stand-ins: `svelte/store` (writable/derived/get) and Tauri's `invoke`
// (records every call and answers from the case's table). Nothing reaches the
// system; nothing in src/lib is changed. A flow case gets fresh copies, so
// module state (overrides.js' layoutLoaded, animations.js' owned) starts over.
//
// A case is one of
//   { name, fn: "hypr.animationsLuaText", args: [...] }         a function's answer
//   { name, const: "hypr.ANIM_CURVES" }                          a table
//   { name, search: "dark", keep: ["page:section:label", …] }    findSettings over
//                                                                the rows the Rust has
//   { name, steps: [{ flow: "overrides.setAccent", args }],      flows, in order, with
//     prefs: {…}, file: {…}, answers: { cmd: value } }           invoke's answers
// and its result is { name, json: JSON.stringify(answer) }.
// An argument { "$preset": "smooth" } is that ANIM_PRESETS entry, { "$preset-state": id }
// animStateFromPreset of it, { "$merged": st } mergeAnimState(st).
// An answer { "$error": "words" } rejects; "$merge_prefs" answers write_prefs
// with `file` merged with the patch (the file keeps it, as user-theme.json would).

import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const lib = process.argv[2];
const cases = JSON.parse(readFileSync(0, "utf8"));

const SVELTE_STORE = `
export function writable(value) {
  const subs = new Set();
  return {
    set(v) { value = v; for (const s of subs) s(value); },
    update(f) { this.set(f(value)); },
    subscribe(s) { subs.add(s); s(value); return () => subs.delete(s); },
  };
}
export function derived(store, fn) {
  const out = writable(undefined);
  store.subscribe((v) => out.set(fn(v)));
  return { subscribe: out.subscribe };
}
export function get(store) {
  let v;
  store.subscribe((x) => (v = x))();
  return v;
}
`;

const TAURI = `
export const calls = [];
export const state = { answers: {}, file: {} };
export function invoke(cmd, args) {
  calls.push([cmd, JSON.parse(JSON.stringify(args ?? {}))]);
  let a = state.answers[cmd];
  if (a === "$merge_prefs") {
    state.file = { ...state.file, ...(args.patch || {}) };
    return Promise.resolve(JSON.parse(JSON.stringify(state.file)));
  }
  if (a && typeof a === "object" && "$error" in a) return Promise.reject(a.$error);
  return Promise.resolve(a === undefined ? null : JSON.parse(JSON.stringify(a)));
}
export const convertFileSrc = (p) => p;
`;

const FILES = ["hypr.js", "overrides.js", "animations.js", "stores.js", "api.js", "pages.js", "search.js"];

let seq = 0;
const root = mkdtempSync(join(tmpdir(), "settings-parity-"));

/** A fresh copy of the modules, imports pointed at the stand-ins. */
async function load() {
  const dir = join(root, String(seq++));
  mkdirSync(dir);
  writeFileSync(join(dir, "package.json"), '{"type":"module"}');
  writeFileSync(join(dir, "__svelte_store.js"), SVELTE_STORE);
  writeFileSync(join(dir, "__tauri.js"), TAURI);
  for (const f of FILES) {
    let src = readFileSync(join(lib, f), "utf8");
    src = src.replaceAll('"svelte/store"', '"./__svelte_store.js"').replaceAll('"@tauri-apps/api/core"', '"./__tauri.js"');
    writeFileSync(join(dir, f), src);
  }
  const m = {};
  for (const f of FILES) m[f.replace(".js", "")] = await import(pathToFileURL(join(dir, f)).href);
  m.tauri = await import(pathToFileURL(join(dir, "__tauri.js")).href);
  return m;
}

function arg(m, a) {
  if (!a || typeof a !== "object" || Array.isArray(a)) return a;
  const preset = (id) => m.hypr.ANIM_PRESETS.find((p) => p.id === id);
  if ("$preset" in a) return preset(a.$preset);
  if ("$preset-state" in a) return m.hypr.animStateFromPreset(preset(a["$preset-state"]));
  if ("$merged" in a) return m.hypr.mergeAnimState(a.$merged);
  return a;
}

const out = [];
const shared = await load();
for (const c of cases) {
  try {
    if (c.fn) {
      const [mod, fn] = c.fn.split(".");
      const r = shared[mod][fn](...(c.args || []).map((a) => arg(shared, a)));
      out.push({ name: c.name, json: JSON.stringify(r === undefined ? null : r) });
    } else if (c.const) {
      const [mod, k] = c.const.split(".");
      out.push({ name: c.name, json: JSON.stringify(shared[mod][k]) });
    } else if (c.search !== undefined) {
      const keep = new Set(c.keep);
      const ix = shared.search.INDEX;
      for (let i = ix.length - 1; i >= 0; i--) if (!keep.has(ix[i].key)) ix.splice(i, 1);
      const r = shared.search.findSettings(c.search).map((e) => [e.key, e.where]);
      out.push({ name: c.name, json: JSON.stringify(r) });
      // the next search case filters again from a full index
      Object.assign(shared, { search: (await load()).search });
    } else if (c.steps) {
      const m = await load();
      m.tauri.state.answers = c.answers || {};
      m.tauri.state.file = c.file || {};
      m.stores.prefs.set(c.prefs || {});
      const toasts = [];
      const errors = [];
      m.stores.currentToast.subscribe((t) => t && toasts.push({ message: t.message, tone: t.tone }));
      m.stores.errorMsg.subscribe((e) => e && errors.push(e));
      for (const s of c.steps) {
        const [mod, fn] = s.flow.split(".");
        try {
          await m[mod][fn](...(s.args || []).map((a) => arg(m, a)));
        } catch (e) {
          // what the page's run() did with a throw: the banner
          errors.push("throw: " + String(e));
        }
      }
      const read = (store) => {
        let v;
        store.subscribe((x) => (v = x))();
        return v;
      };
      const r = {
        calls: m.tauri.calls,
        prefs: read(m.stores.prefs),
        layout: read(m.overrides.layout),
        // the order of its keys is what animations.json is written in
        anim_json: JSON.stringify(read(m.animations.anim) ?? null),
        toasts,
        errors,
      };
      out.push({ name: c.name, json: JSON.stringify(r) });
    }
  } catch (e) {
    out.push({ name: c.name, json: JSON.stringify({ threw: String(e) }) });
  }
}
rmSync(root, { recursive: true, force: true });
process.stdout.write(JSON.stringify(out));
