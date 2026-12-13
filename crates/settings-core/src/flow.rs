//! What the page's flows share: the stores they read and write and what they
//! say. `overrides.js` and `animations.js` kept module state (`layout`,
//! `layoutLoaded`, `anim`, `owned`) beside stores.js' `prefs`, and spoke
//! through `flashApplied`/`toast` and `errorMsg`; here that is [`Stores`] and
//! [`Effects`].
//!
//! A flow is an async fn over an [`Api`](crate::api::Api), a `&mut Stores`
//! and a `&mut Effects`. The window runs it in a task on a copy of its
//! stores and takes back only what the flow touched ([`Stores::merge_into`]),
//! so two flows in flight on two pages do not undo each other.

use serde_json::{json, Value};

use crate::hypr::animations;
use crate::js::Val;
use crate::overrides::Layout;

/// What changed while a flow ran.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Touched {
    pub prefs: bool,
    /// The prefs were set whole (an answer of the file), not just patched.
    pub prefs_whole: bool,
    pub layout: bool,
    pub anim: bool,
}

/// The stores: stores.js' `prefs`, overrides.js' `layout`, animations.js'
/// `anim`, with the module flags beside them.
#[derive(Debug, Clone, PartialEq)]
pub struct Stores {
    /// user-theme.json as `read_prefs` / `write_prefs` answered (`{}` at first).
    pub prefs: Value,
    /// The layout numbers user.lua is generated from.
    pub layout: Layout,
    /// The layout reflects the compositor (`layoutLoaded`): until then it holds
    /// compiled-in defaults, and writing those would reset the person's gaps.
    pub layout_loaded: bool,
    /// animations.json as merged (`null` until `loadAnim`).
    pub anim: Option<Val>,
    /// animations.json exists: the Animations page owns Hyprland's animations.
    pub anim_owned: bool,
    pub touched: Touched,
    /// The keys a fork patched (`patch_prefs`), in order: merged onto the
    /// window's prefs as they are by then, not as they were when it forked.
    pub patches: Vec<(String, Value)>,
}

impl Default for Stores {
    fn default() -> Self {
        Stores {
            prefs: json!({}),
            layout: Layout::default(),
            layout_loaded: false,
            anim: None,
            anim_owned: false,
            touched: Touched::default(),
            patches: Vec::new(),
        }
    }
}

impl Stores {
    /// `prefs.set(v)`.
    pub fn set_prefs(&mut self, v: Value) {
        self.prefs = v;
        self.touched.prefs = true;
        self.touched.prefs_whole = true;
        self.patches.clear();
    }

    /// `prefs.update(p => ({ ...p, [key]: value }))`.
    pub fn patch_prefs(&mut self, key: &str, value: Value) {
        if !self.prefs.is_object() {
            self.prefs = json!({});
        }
        if let Some(o) = self.prefs.as_object_mut() {
            o.insert(key.to_string(), value.clone());
        }
        self.touched.prefs = true;
        self.patches.push((key.to_string(), value));
    }

    pub fn set_layout(&mut self, l: Layout) {
        self.layout = l;
        self.touched.layout = true;
    }

    pub fn set_anim(&mut self, v: Val) {
        self.anim = Some(v);
        self.touched.anim = true;
    }

    pub fn set_anim_owned(&mut self, owned: bool) {
        self.anim_owned = owned;
        self.touched.anim = true;
    }

    /// A copy to run a flow on, with nothing touched yet.
    pub fn fork(&self) -> Stores {
        Stores {
            touched: Touched::default(),
            patches: Vec::new(),
            ..self.clone()
        }
    }

    /// Put what this (forked) copy touched back into `into`.
    pub fn merge_into(self, into: &mut Stores) {
        if self.touched.prefs_whole {
            into.prefs = self.prefs;
        } else if self.touched.prefs {
            // only patched: onto the prefs as they are now (another write
            // may have landed since this copy was made)
            for (k, v) in self.patches {
                into.patch_prefs(&k, v);
            }
            into.patches.clear();
        }
        if self.touched.layout {
            into.layout = self.layout;
            into.layout_loaded = self.layout_loaded;
        }
        if self.touched.anim {
            into.anim = self.anim;
            into.anim_owned = self.anim_owned;
        }
    }

    /// `effectiveAccent`: the accent the person picked, "" when they never did.
    pub fn effective_accent(&self) -> String {
        crate::look::effective_accent(&self.prefs)
    }

    /// `Number(get(prefs).animationSpeed ?? 1)`.
    pub fn animation_speed(&self) -> f64 {
        match self.prefs.get("animationSpeed") {
            None | Some(Value::Null) => 1.0,
            Some(v) => Val::from_value(v).to_number(),
        }
    }

    /// The Animations page's state (`$anim`), the default until it is read.
    pub fn anim_or_default(&self) -> Val {
        self.anim
            .clone()
            .unwrap_or_else(animations::default_anim_state)
    }
}

/// A toast's tone (stores.js `toast(message, tone)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Info,
    Success,
    Warning,
    Danger,
}

impl Tone {
    pub fn name(self) -> &'static str {
        match self {
            Tone::Info => "info",
            Tone::Success => "success",
            Tone::Warning => "warning",
            Tone::Danger => "danger",
        }
    }
}

/// One toast a flow asked for. `message` may name the thing in `**bold**`.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub message: String,
    pub tone: Tone,
}

/// What a flow said: the toasts in order (one shows at a time — the last
/// replaces the rest) and what it put in the error banner (`errorMsg.set`,
/// in order; the banner shows the last).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Effects {
    pub said: Vec<Said>,
    pub errors: Vec<String>,
}

impl Effects {
    /// `toast(message, tone)`.
    pub fn toast(&mut self, message: impl Into<String>, tone: Tone) {
        self.said.push(Said {
            message: message.into(),
            tone,
        });
    }

    /// `flashApplied(msg = "Applied")`: a past-tense confirmation.
    pub fn applied(&mut self, message: impl Into<String>) {
        self.toast(message, Tone::Success);
    }

    /// `errorMsg.set(String(e))`.
    pub fn error(&mut self, e: impl Into<String>) {
        self.errors.push(e.into());
    }

    /// The toast that shows when the flow is over.
    pub fn last(&self) -> Option<&Said> {
        self.said.last()
    }

    /// What the banner shows when the flow is over.
    pub fn banner(&self) -> Option<&str> {
        self.errors.last().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_lands_on_the_prefs_as_they_are_now() {
        let mut window = Stores::default();
        window.set_prefs(json!({ "accent": "#111111" }));
        // set_transparency forks, then another write lands first
        let mut fork = window.fork();
        fork.patch_prefs("windowTransparency", json!(true));
        let mut other = window.fork();
        other.set_prefs(json!({ "accent": "#222222", "gameLevel": "ultra" }));
        other.merge_into(&mut window);
        fork.merge_into(&mut window);
        assert_eq!(
            window.prefs,
            json!({ "accent": "#222222", "gameLevel": "ultra", "windowTransparency": true })
        );
        // a whole answer still replaces
        let mut f = window.fork();
        f.set_prefs(json!({ "accent": "#333333" }));
        f.merge_into(&mut window);
        assert_eq!(window.prefs, json!({ "accent": "#333333" }));
    }
}
