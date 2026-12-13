//! `src/lib/animations.js`: the Animations page's write-through glue — one
//! store, one apply path. The state lives in
//! `~/.config/quickshell/animations.json` (`ewe-conf set
//! desktop.animations.detail` since RFC-001, which generates
//! `hypr/generated/animations.lua` itself); every change also applies the
//! same statements live and asks the shell to re-read, so what you feel is
//! exactly what the next reload reads.

use crate::api::Api;
use crate::flow::{Effects, Stores};
use crate::hypr::animations::{self, animations_lua_lines, default_anim_state, merge_anim_state};
use crate::js::Val;

/// Where the state is (relative to `~/.config`).
pub const JSON_PATH: &str = "quickshell/animations.json";
/// What ewe-conf generates from it.
pub const LUA_PATH: &str = "hypr/generated/animations.lua";

/// `loadAnim()`: the store from disk (the defaults when the file is absent
/// or unreadable). A file that parses at all marks the page the owner.
pub async fn load_anim(api: &Api, st: &mut Stores) {
    let parsed = match api.read_config(JSON_PATH.into()).await {
        Ok(text) => Val::parse(&text).ok(),
        Err(_) => None,
    };
    let st_val = parsed.filter(Val::truthy);
    st.set_anim_owned(st_val.is_some());
    st.set_anim(match st_val {
        Some(v) => merge_anim_state(Some(&v)),
        None => default_anim_state(),
    });
}

/// `applyAnim(next, msg)`: persist and apply a whole next state. Nothing is
/// written until the person changes something, so an untouched install keeps
/// hyprland.lua's own defaults.
pub async fn apply_anim(api: &Api, st: &mut Stores, fx: &mut Effects, next: Val, msg: &str) {
    st.set_anim(next.clone());
    let mult = st.animation_speed();
    let run = async {
        api.write_config(JSON_PATH.into(), next.stringify(2) + "\n")
            .await?;
        api.run_evals(animations_lua_lines(&next, mult)).await?;
        // the shell reads animations.json too (its durations and easing
        // follow the page): both halves change feel in the same breath
        api.poke_shell().await
    };
    match run.await {
        Ok(()) => {
            st.set_anim_owned(true);
            fx.applied(msg);
        }
        Err(e) => fx.error(e),
    }
}

/// `patchLeaf(leaf, patch)`: one leaf's keys over the current state, applied.
pub async fn patch_leaf(api: &Api, st: &mut Stores, fx: &mut Effects, leaf: &str, patch: &Val) {
    let cur = st.anim_or_default();
    let next = patched(&cur, leaf, patch);
    apply_anim(api, st, fx, next, "Applied").await;
}

/// `{ ...st, anims: { ...st.anims, [leaf]: { ...st.anims[leaf], ...patch } } }`.
pub fn patched(cur: &Val, leaf: &str, patch: &Val) -> Val {
    let empty = Val::obj();
    let anims = cur.get("anims").unwrap_or(&empty);
    let mut new_anims = Val::spread(&[anims]);
    let old_leaf = anims.get(leaf).unwrap_or(&Val::Null);
    new_anims.set(leaf, Val::spread(&[old_leaf, patch]));
    let mut next = Val::spread(&[cur]);
    next.set("anims", new_anims);
    next
}

/// `reapplyForSpeed()`: once animations.lua exists it carries the
/// multiplier, so a speed change applies it again. `false` when the page has
/// never written anything (only the fallback multiplier block then).
pub async fn reapply_for_speed(api: &Api, st: &mut Stores, fx: &mut Effects) -> bool {
    if !st.anim_owned {
        let readable = match api.read_config(JSON_PATH.into()).await {
            Ok(text) => Val::parse(&text).is_ok(),
            Err(_) => false,
        };
        if !readable {
            return false;
        }
        if st.anim.is_none() {
            load_anim(api, st).await;
        }
        st.set_anim_owned(true);
    }
    let cur = st.anim_or_default();
    apply_anim(api, st, fx, cur, "Applied").await;
    true
}

/// The Animations page's master switch (`setEnabled` in Animations.svelte):
/// coming back from off restores a sane multiplier first — the in-shell
/// fallback's "Off" is `animationSpeed = 0`, which would keep everything
/// frozen.
pub async fn set_enabled(
    api: &Api,
    st: &mut Stores,
    fx: &mut Effects,
    on: bool,
) -> Result<(), String> {
    if on && st.animation_speed() <= 0.0 {
        crate::overrides::set_animation_speed(api, st, fx, 1.0).await?;
    }
    let mut next = Val::spread(&[&st.anim_or_default()]);
    next.set("enabled", Val::Bool(on));
    apply_anim(
        api,
        st,
        fx,
        next,
        if on {
            "Animations on"
        } else {
            "Animations off"
        },
    )
    .await;
    Ok(())
}

/// A Character card (`applyAnim(animStateFromPreset(p), p.name + " applied")`).
pub async fn apply_preset(api: &Api, st: &mut Stores, fx: &mut Effects, id: &str) {
    if let Some(p) = animations::preset(id) {
        let msg = format!("{} applied", p.name);
        apply_anim(api, st, fx, animations::anim_state_from_preset(p), &msg).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_keeps_every_key_in_its_place() {
        let cur = default_anim_state();
        let next = patched(
            &cur,
            "fade",
            &Val::from_pairs([("ms", Val::Num(400.0)), ("extra", Val::Bool(true))]),
        );
        let fade = next.get("anims").and_then(|a| a.get("fade")).unwrap();
        assert_eq!(
            fade.stringify(0),
            r#"{"on":true,"ms":400,"curve":"quick","extra":true}"#
        );
        assert_eq!(
            next.get("anims").unwrap().entries()[2].0,
            "fade",
            "fade stays third"
        );
    }
}
