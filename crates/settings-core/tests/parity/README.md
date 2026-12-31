# The hypr parity harness

`tests/hypr_parity.rs` holds the Rust port of the page's logic to the old page's
JavaScript (Settings 0.27.1, `src/lib/*.js`): the same cases go to both, the
answers must be the same bytes.

- `run.mjs` runs the JavaScript under node: it copies `hypr.js`, `overrides.js`,
  `animations.js`, `stores.js`, `api.js`, `pages.js` and `search.js` into a
  throwaway folder with `svelte/store` and Tauri's `invoke` replaced by
  stand-ins (the stand-in records every call and answers from the case).
- `expected.json` is the JavaScript's answers, recorded. With node and `src/lib`
  present the test runs the JavaScript live and fails when this file is behind;
  without them (CI without node, after the switch removes `src/`) the Rust is
  held to the file.

## Add a case

1. In `cases()` (hypr_parity.rs) add a `json!` case with a unique `name`:
   - a function: `{ "name", "fn": "hypr.windowRulesLuaText", "args": [...] }`
     (`{ "$preset": id }`, `{ "$preset-state": id }`, `{ "$merged": st }` are
     argument shorthands both sides understand);
   - a table: `{ "name", "const": "hypr.KB_PRESETS" }`;
   - a search: `{ "name", "search": "wifi" }` (compared over the rows the Rust
     index has — fill your page's table in `search.rs` first);
   - flows: `{ "name", "steps": [{ "flow": "overrides.setTiling", "args": [false] }],
     "prefs": {…}, "file": {…}, "answers": { "cmd": value | {"$error": "…"} |
     "$merge_prefs" } }` — compared call for call, then the stores, the toasts
     and the banner.
2. Give the Rust its arm: `call()` for a function (build the answer as a
   `js::Val` in the JavaScript's key order), `constant()` for a table, `flows()`
   for a flow.
3. `PARITY_UPDATE=1 cargo test -p settings-core --test hypr_parity` records the
   JavaScript's answers into `expected.json`; then plain `cargo test` must pass.
   Commit both.

Numbers in generated text go through `js::num` (`${x}`) and `js::to_fixed`;
`Math.round` is `js::round`; `Object.keys(..).sort()` is `js::cmp_utf16`; a
number in a JSON value is `js::num_json` (6, not 6.0). Feed the odd inputs a
hand-edited file can hold — strings for numbers, missing keys, `\r\n` — the
JavaScript has an answer for each and so must the Rust.

One exception: where the JavaScript wrote a value that is no number, no known
name or no colour into Lua or hypridle.conf, the Rust writes the default (the
files come out of the synced ewe.conf, and Hyprland runs the text). Those pieces
are listed one by one in `SAFER` (hypr_parity.rs), over the recorded answers.
