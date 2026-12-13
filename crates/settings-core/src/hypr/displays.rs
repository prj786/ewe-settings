//! hypr.js, the displays part (HyprMon.qml) — **the desktop slice ports it**:
//! `specFromMonitor`, `matchId`, `keyFor`, `modeRes`, `modeHz`, `snapshot`,
//! `luaArgs`, `monitorsLuaText`, `verifyAgainst`, `modeMapFor`, `scaleValid`,
//! `nearestValidScale`, `scaleOptions`, `specW`, `specH`.
//!
//! Byte-identical output is the contract (monitors.lua is also written by the
//! shell): numbers through [`crate::js::num`] / [`crate::js::to_fixed`],
//! `Math.round` as [`crate::js::round`], strings through
//! [`super::lua_esc`], `Object.keys(..).sort()` as [`crate::js::cmp_utf16`].
//! Add a parity case per function (`tests/parity/README.md`).
