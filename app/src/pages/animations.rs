//! Animations (Animations.svelte): the master switch and the speed (one
//! multiplier for the whole desktop, the shell's own motion too), the
//! Character presets, and Fine-tune: one row per animation with its settings
//! folded under it. Every change goes through animations.js' one path
//! (settings_core::animations): animations.json through ewe-conf, the same
//! statements applied live, the shell asked to read again.

use std::collections::{BTreeMap, BTreeSet};

use ewe::iced::widget::{button as iced_button, column, text};
use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{icon_button, switch};
use settings_core::hypr::animations::{
    ANIM_CURVES, ANIM_LEAVES, ANIM_PRESETS, Leaf, anim_preset_match, curve_label, style_label,
};
use settings_core::js::{self, Val};
use settings_core::{animations as flows, overrides};

use super::{Layers, PageMsg};
use crate::app::Message;
use crate::cx::{Cx, Ran};
use crate::grid::fill_grid;
use crate::parts::{
    Range, SliderHold, choices, group, page, row_of, seg, select_row, slider_row, toggle_row,
};
use crate::style;

#[derive(Default)]
pub struct State {
    /// A change is on its way (the rows are dimmed).
    pub busy: bool,
    /// The Fine-tune rows unfolded.
    pub open: BTreeSet<&'static str>,
    /// The Duration and Pop-in scale sliders between drag and write.
    pub dur: BTreeMap<&'static str, SliderHold>,
    pub pct: BTreeMap<&'static str, SliderHold>,
    /// The state file was asked for (`loadAnim` on mount).
    pub asked: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// The master switch.
    Enabled(bool),
    /// Slow · Normal · Fast.
    Speed(f64),
    /// A Character card.
    Preset(&'static str),
    /// One animation's keys (on, ms, curve, style, pct).
    Leaf(&'static str, Val),
    /// A Fine-tune row folded or unfolded.
    Fold(&'static str),
    DurMoved(&'static str, f64),
    DurReleased(&'static str),
    PctMoved(&'static str, f64),
    PctReleased(&'static str),
    Ran(Box<Ran>),
}

fn m(msg: Msg) -> Message {
    Message::Page(PageMsg::Animations(msg))
}

/// The speed pills: Off lives in the master switch.
const SPEEDS: [(f64, &str); 3] = [(0.6, "Slow"), (1.0, "Normal"), (2.0, "Fast")];

pub fn open(st: &mut State, cx: &mut Cx) -> Task<Message> {
    st.asked = true;
    crate::job!(cx, |r| m(Msg::Ran(Box::new(r))), |api, st, fx, out| {
        flows::load_anim(api, st).await;
    })
}

/// `run(fn)`: busy while it runs; a throw is only logged (the page did
/// `console.error`) — the flows put their own errors in the banner.
fn run(st: &mut State, cx: &Cx, msg: Msg) -> Task<Message> {
    st.busy = true;
    let done = |r| m(Msg::Ran(Box::new(r)));
    match msg {
        Msg::Enabled(on) => crate::job!(cx, done, |api, st, fx, out| {
            flows::set_enabled(api, st, fx, on).await?;
        }),
        Msg::Speed(v) => crate::job!(cx, done, |api, st, fx, out| {
            overrides::set_animation_speed(api, st, fx, v).await?;
        }),
        Msg::Preset(id) => crate::job!(cx, done, |api, st, fx, out| {
            flows::apply_preset(api, st, fx, id).await;
        }),
        Msg::Leaf(leaf, patch) => crate::job!(cx, done, |api, st, fx, out| {
            flows::patch_leaf(api, st, fx, leaf, &patch).await;
        }),
        _ => Task::none(),
    }
}

pub fn update(st: &mut State, cx: &mut Cx, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Enabled(_) | Msg::Speed(_) | Msg::Preset(_) | Msg::Leaf(..) => run(st, cx, msg),
        Msg::Fold(leaf) => {
            if !st.open.remove(leaf) {
                st.open.insert(leaf);
            }
            Task::none()
        }
        Msg::DurMoved(leaf, v) => {
            st.dur.entry(leaf).or_default().moved(v);
            Task::none()
        }
        Msg::DurReleased(leaf) => match st.dur.entry(leaf).or_default().released() {
            Some(v) => run(
                st,
                cx,
                Msg::Leaf(leaf, Val::from_pairs([("ms", Val::Num(v))])),
            ),
            None => Task::none(),
        },
        Msg::PctMoved(leaf, v) => {
            st.pct.entry(leaf).or_default().moved(v);
            Task::none()
        }
        Msg::PctReleased(leaf) => match st.pct.entry(leaf).or_default().released() {
            Some(v) => run(
                st,
                cx,
                Msg::Leaf(leaf, Val::from_pairs([("pct", Val::Num(v))])),
            ),
            None => Task::none(),
        },
        Msg::Ran(mut r) => {
            st.busy = false;
            cx.landed(&mut r);
            if let Some(e) = r.failed {
                eprintln!("ewe-settings: animations: {e}");
            }
            // the sliders let go of what they held once the state has it
            if let Some(anim) = &cx.stores.anim {
                for l in &ANIM_LEAVES {
                    let a = anim.get("anims").and_then(|x| x.get(l.leaf));
                    let num = |k: &str| {
                        a.and_then(|a| a.get(k))
                            .map(Val::to_number)
                            .unwrap_or(f64::NAN)
                    };
                    if let Some(h) = st.dur.get_mut(l.leaf) {
                        h.settle(num("ms"));
                    }
                    if let Some(h) = st.pct.get_mut(l.leaf) {
                        h.settle(num("pct"));
                    }
                }
            }
            Task::none()
        }
    }
}

/// The row's summary while folded: "280 ms · Snap · Pop in", or "Off".
fn summary(d: &Leaf, a: Option<&Val>) -> String {
    let Some(a) = a.filter(|a| a.truthy() && js::truthy_of(a.get("on"))) else {
        return "Off".into();
    };
    let ms = format!("{} ms", js::string_of(a.get("ms")));
    let curve = match a.get("curve") {
        Some(c) if c.truthy() => curve_label(&c.to_js_string()).to_string(),
        _ => String::new(),
    };
    let style = if d.styles.is_some() {
        let s = a
            .get("style")
            .filter(|v| v.truthy())
            .map(Val::to_js_string)
            .unwrap_or_default();
        style_label(&s).unwrap_or_default().to_string()
    } else {
        String::new()
    };
    [ms, curve, style]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn view<'a>(st: &'a State, cx: &'a Cx) -> Element<'a, Message> {
    let title = "Animations";
    let desc = "How windows, workspaces and panels move.";
    let Some(anim) = cx.stores.anim.as_ref().filter(|_| st.asked) else {
        let g = group("Overall")
            .first(true)
            .row(row_of("").sub("Reading the animations…"));
        return page(cx, title, desc, None, vec![g.view(cx)]);
    };
    let s = ewe::theme::tokens().size;
    let mult = cx.stores.animation_speed();
    let all_on = js::truthy_of(anim.get("enabled")) && mult > 0.0;
    let active = if all_on { anim_preset_match(anim) } else { "" };
    let busy = st.busy;

    let speed = SPEEDS
        .iter()
        .find(|(v, _)| (mult - v).abs() < 0.01)
        .map_or(f64::NAN, |(v, _)| *v);
    let overall = group("Overall")
        .first(true)
        .row(toggle_row(
            "Animations",
            "Windows, workspaces, fades and panels",
            all_on,
            busy,
            |v| m(Msg::Enabled(v)),
        ))
        .row(
            row_of("Speed")
                .sub("Paces the whole desktop, and every duration below")
                .dim(!all_on)
                .trail(seg(SPEEDS.to_vec(), speed, busy || !all_on, |v| {
                    m(Msg::Speed(v))
                })),
        );

    // the Character cards, three across at full width
    let cards: Vec<Element<'a, Message>> = ANIM_PRESETS
        .iter()
        .map(|p| {
            let on = active == p.id;
            let disabled = busy || !all_on;
            let t = ewe::theme::tokens();
            let name = text(p.name)
                .size(t.size.font_lg)
                .line_height(ewe::iced::Pixels(t.size.line_lg))
                .font(ewe::font::sans(ewe::iced::font::Weight::Semibold))
                .class(if disabled {
                    TextClass::Disabled
                } else {
                    TextClass::Primary
                });
            let sub = styled(Type::Body, p.sub).class(TextClass::Secondary);
            let body = column![name, sub].spacing(s.space_xxs).width(Length::Fill);
            iced_button(body)
                .padding(s.space_s + s.space_xs + ewe::theme::tokens().shape.border_1)
                .width(Length::Fill)
                .class(style::choice_card(on))
                .on_press_maybe((!disabled).then_some(m(Msg::Preset(p.id))))
                .into()
        })
        .collect();
    let character = group("Character")
        .desc(if all_on && active.is_empty() {
            "Custom: your own mix from Fine-tune below."
        } else {
            ""
        })
        .bare()
        .setting("Character", fill_grid(cards, 7.0 * s.control_md, s.space_s));

    let mut fine = group("Fine-tune")
        .desc("Changes apply at once. Open a window or switch workspaces to see them.");
    for d in &ANIM_LEAVES {
        let a = anim.get("anims").and_then(|x| x.get(d.leaf));
        let leaf_on = a.map(|a| js::truthy_of(a.get("on"))).unwrap_or(false);
        let opened = st.open.contains(d.leaf);
        let leaf = d.leaf;
        let sw = switch(leaf_on);
        let sw = if busy || !all_on {
            sw
        } else {
            sw.on_toggle(move |v| m(Msg::Leaf(leaf, Val::from_pairs([("on", Val::Bool(v))]))))
        };
        let caret = icon_button(
            if opened && leaf_on {
                "chevron-up"
            } else {
                "chevron-down"
            },
            if opened {
                "Hide settings"
            } else {
                "Show settings"
            },
        )
        .variant(ewe::theme::IconVariant::Ghost)
        .size(ControlSize::Sm)
        .on_press_maybe((leaf_on && all_on).then_some(m(Msg::Fold(leaf))));
        fine = fine.row(
            row_of(d.label)
                .sub(summary(d, a))
                .dim(busy || !all_on)
                .trail(sw)
                .trail(caret),
        );
        if opened && leaf_on && all_on {
            let a = a.expect("an animation that is on has its keys");
            let num = |k: &str| a.get(k).map(Val::to_number).unwrap_or(f64::NAN);
            let dur = st.dur.get(leaf).copied().unwrap_or_default();
            fine = fine.row(
                slider_row(
                    "Duration",
                    &dur,
                    num("ms"),
                    Range {
                        from: 80.0,
                        to: 800.0,
                        step: 20.0,
                        unit: " ms",
                    },
                    busy,
                    move |v| m(Msg::DurMoved(leaf, v)),
                    m(Msg::DurReleased(leaf)),
                )
                .indent(true),
            );
            let curve = a.get("curve").map(Val::to_js_string).unwrap_or_default();
            let curves: Vec<(&str, &str)> = ANIM_CURVES.iter().map(|c| (c.id, c.label)).collect();
            fine = fine.row(
                select_row("Curve", choices(&curves), &curve, busy, move |v| {
                    m(Msg::Leaf(leaf, Val::from_pairs([("curve", Val::Str(v))])))
                })
                .indent(true),
            );
            let style = a
                .get("style")
                .filter(|v| v.truthy())
                .map(Val::to_js_string)
                .unwrap_or_default();
            if let Some(styles) = d.styles {
                let opts: Vec<(&str, &str)> = styles
                    .iter()
                    .map(|s| (*s, style_label(s).unwrap_or(s)))
                    .collect();
                fine = fine.row(
                    select_row("Style", choices(&opts), &style, busy, move |v| {
                        m(Msg::Leaf(leaf, Val::from_pairs([("style", Val::Str(v))])))
                    })
                    .indent(true),
                );
            }
            if style == "popin" {
                let pct = js::or_nullish(a.get("pct"), Val::Num(88.0)).to_number();
                let hold = st.pct.get(leaf).copied().unwrap_or_default();
                fine = fine.row(
                    slider_row(
                        "Pop-in scale",
                        &hold,
                        pct,
                        Range {
                            from: 60.0,
                            to: 98.0,
                            step: 1.0,
                            unit: "%",
                        },
                        busy,
                        move |v| m(Msg::PctMoved(leaf, v)),
                        m(Msg::PctReleased(leaf)),
                    )
                    .indent(true),
                );
            }
        }
    }
    page(
        cx,
        title,
        desc,
        None,
        vec![overall.view(cx), character.view(cx), fine.view(cx)],
    )
}

pub fn layers<'a>(_st: &'a State, _cx: &'a Cx) -> Layers<'a> {
    Layers::default()
}

pub fn subscription(_st: &State, _cx: &Cx) -> Subscription<Message> {
    Subscription::none()
}

/// The reference scenes (mock-shots.sh): unfolded, scrolled, off, custom.
pub fn scene(st: &mut State, cx: &mut Cx, scene: &str) -> Task<Message> {
    match scene {
        "animations-expanded" => {
            st.open.insert("windows");
            crate::demo::scroll_to_group("Fine-tune")
        }
        "animations-end" => crate::demo::scroll_end(),
        "animations-off" => {
            if let Some(a) = cx.stores.anim.as_mut() {
                a.set("enabled", Val::Bool(false));
            }
            Task::none()
        }
        "animations-custom" => {
            if let Some(w) = cx
                .stores
                .anim
                .as_mut()
                .and_then(|a| a.get_mut("anims"))
                .and_then(|x| x.get_mut("windows"))
            {
                w.set("ms", Val::Num(340.0));
            }
            Task::none()
        }
        _ => Task::none(),
    }
}

/// dev-mock.html's answers this page owns (None: not this page's command).
pub fn demo(
    _d: &crate::demo::Demo,
    _cmd: &str,
    _args: &serde_json::Value,
) -> Option<Result<serde_json::Value, String>> {
    None
}

/// What a `--shot` scene changes in the demo's answers for this page.
pub fn demo_scene(_d: &mut crate::demo::Demo, _scene: &str) {}
