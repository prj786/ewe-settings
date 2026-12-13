//! hypr.js, the input part — **the devices slice ports it**: `INPUT_DEFAULTS`,
//! `INPUT_OPTIONS`, `parseInputBlocks` (hyprctl's `--batch getoption`
//! answer: `int:`, `float:`, `bool:`, `str:` with `[[EMPTY]]`), `inputLua`,
//! `deviceLua`, `isTouchpadName`, `KB_VARIANTS`, `GRP_OPTIONS`,
//! `KB_PRESETS`, `kbActiveList`. `crate::js::parse_int` / `parse_float` are
//! JavaScript's; the batch answer splits on `/\n\s*\n/` as
//! [`crate::overrides::split_blocks`] does.
