//! VPNs (Network.svelte): the inline credentials form under a VPN that
//! failed for want of its user name and password (nothing in ewe is a
//! NetworkManager secret agent, so they are stored IN the profile —
//! `password-flags=0`, a root-only file — and the switch works from then
//! on), and the Add a VPN sheet (an L2TP/IPsec profile from its four facts,
//! or an OpenVPN / WireGuard file). Definitions sync through the one file;
//! secrets go to NetworkManager alone (`vpn_set_secrets`, `vpn_add_l2tp`),
//! never to ewe.conf.

use std::path::PathBuf;

use ewe::dialog::{FileFilter, OpenRequest};
use ewe::iced::widget::{row, space};
use ewe::prelude::*;
use ewe::widget::{Sheet, button, select, sheet, text_field};
use settings_core::net::VPN_KINDS;

use super::look::{Secret, error_line, form, helper};
use super::{Msg, m};
use crate::app::Message;
use crate::parts::Choice;

/// The User name field of the credentials form (it takes the focus).
pub const CRED_USER: &str = "net-cred-user";

/// The credentials form (one VPN at a time).
#[derive(Debug, Default)]
pub struct Cred {
    /// The VPN whose form is open ("" — none).
    pub target: String,
    pub user: String,
    pub pass: Secret,
    pub psk: Secret,
    pub needs_psk: bool,
    pub error: String,
}

impl Cred {
    /// `closeCredentials()`: the user name stays, the secrets go.
    pub fn close(&mut self) {
        self.target.clear();
        self.pass.clear();
        self.psk.clear();
        self.error.clear();
    }
}

/// The Add a VPN sheet. What was typed stays while the page is open (the
/// sheet only hides on Cancel), as it did.
#[derive(Debug)]
pub struct Add {
    pub open: bool,
    /// "l2tp", "openvpn" or "wireguard".
    pub kind: String,
    pub name: String,
    pub gateway: String,
    pub user: String,
    pub pass: Secret,
    pub psk: Secret,
    pub path: String,
    pub busy: bool,
    pub error: String,
}

impl Default for Add {
    fn default() -> Self {
        Add {
            open: false,
            kind: "l2tp".into(),
            name: String::new(),
            gateway: String::new(),
            user: String::new(),
            pass: Secret::default(),
            psk: Secret::default(),
            path: String::new(),
            busy: false,
            error: String::new(),
        }
    }
}

impl Add {
    pub fn l2tp(&self) -> bool {
        self.kind == "l2tp"
    }

    /// Add VPN may be pressed (and Enter submits).
    pub fn ready(&self) -> bool {
        use settings_core::js::trim;
        !self.busy
            && if self.l2tp() {
                !trim(&self.name).is_empty()
                    && !trim(&self.gateway).is_empty()
                    && !self.user.is_empty()
                    && !self.pass.is_empty()
            } else {
                !trim(&self.path).is_empty()
            }
    }

    /// After a VPN was added: every field empty again.
    pub fn reset(&mut self) {
        self.name.clear();
        self.gateway.clear();
        self.user.clear();
        self.pass.clear();
        self.psk.clear();
        self.path.clear();
    }

    /// The file chooser for an OpenVPN or WireGuard file.
    pub fn pick(&self) -> Task<Message> {
        let filter = if self.kind == "openvpn" {
            FileFilter::new("OpenVPN profile")
                .glob("*.ovpn")
                .glob("*.conf")
        } else {
            FileFilter::new("WireGuard config").glob("*.conf")
        };
        ewe::dialog::open_file(OpenRequest::new("Add a VPN").filter(filter))
            .map(|p: Option<Vec<PathBuf>>| m(Msg::AddPicked(p)))
    }
}

/// `.select-trigger`: the trigger as wide as the value it shows (at least
/// `4 × control-md`, at most `10 ×`) — iced's pick list at `Shrink` takes
/// its widest option instead, so the width is the value's, measured, plus
/// what the pick list adds around a label (its handle and padding).
fn trigger_width(label: &str) -> f32 {
    use ewe::iced::advanced::text::{self as core_text, Paragraph as _};
    let s = ewe::theme::tokens().size;
    let f = ControlSize::Md.field();
    let p = <ewe::Renderer as core_text::Renderer>::Paragraph::with_text(core_text::Text {
        content: label,
        bounds: ewe::iced::Size::INFINITE,
        size: ewe::iced::Pixels(f.font_size),
        line_height: core_text::LineHeight::Absolute(ewe::iced::Pixels(f.line_height)),
        font: ewe::font::SANS,
        align_x: core_text::Alignment::Default,
        align_y: ewe::iced::alignment::Vertical::Center,
        shaping: core_text::Shaping::Advanced,
        wrapping: core_text::Wrapping::None,
    });
    (p.min_width() + f.font_size + 3.0 * f.padding_x).clamp(4.0 * s.control_md, 10.0 * s.control_md)
}

/// The form under a VPN that needs its credentials once.
pub fn cred_form<'a>(c: &'a Cred, busy: bool) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let submit = (!busy).then(|| m(Msg::CredSave(c.target.clone())));
    let mut items: Vec<Element<'a, Message>> = vec![helper(
        "This VPN needs your user name and password once. They're kept with it, so the switch works from then on.",
    )];
    let mut user = text_field("", c.user.clone())
        .label("User name")
        .id(CRED_USER)
        .on_input(|v| m(Msg::CredUser(v)));
    let mut pass = text_field("", c.pass.expose())
        .label("Password")
        .secure(true)
        .on_input(|v| m(Msg::CredPass(Secret::new(v))));
    if let Some(sm) = &submit {
        user = user.on_submit(sm.clone());
        pass = pass.on_submit(sm.clone());
    }
    items.push(user.into());
    items.push(pass.into());
    if c.needs_psk {
        let mut psk = text_field("", c.psk.expose())
            .label("Pre-shared key")
            .optional(true)
            .secure(true)
            .on_input(|v| m(Msg::CredPsk(Secret::new(v))));
        if let Some(sm) = &submit {
            psk = psk.on_submit(sm.clone());
        }
        items.push(psk.into());
    }
    if !c.error.is_empty() {
        items.push(error_line(c.error.clone()));
    }
    items.push(
        row![
            space().width(Length::Fill),
            button("Cancel").on_press(m(Msg::CredCancel)),
            button(if busy { "Connecting…" } else { "Connect" })
                .primary()
                .on_press_maybe(submit),
        ]
        .spacing(s.space_s)
        .align_y(Alignment::Center)
        .into(),
    );
    form(items)
}

/// The Add a VPN sheet.
pub fn add_sheet<'a>(a: &'a Add) -> Sheet<'a, Message> {
    let s = ewe::theme::tokens().size;
    let submit = a.ready().then(|| m(Msg::AddSubmit));
    let kinds: Vec<Choice> = VPN_KINDS
        .iter()
        .map(|(v, l)| Choice {
            value: v.to_string(),
            label: l.to_string(),
        })
        .collect();
    let current = kinds.iter().find(|k| k.value == a.kind).cloned();
    let width = trigger_width(current.as_ref().map_or("", |c| c.label.as_str()));
    let kind = select(kinds, current)
        .label("Type")
        .width(width)
        .on_change(|c: Choice| m(Msg::AddKind(c.value)));
    let mut items: Vec<Element<'a, Message>> = vec![kind.into()];
    let with_submit = |f: ewe::widget::TextField<'a, Message>| match &submit {
        Some(sm) => f.on_submit(sm.clone()),
        None => f,
    };
    if a.l2tp() {
        items.push(
            with_submit(
                text_field("Work", a.name.clone())
                    .label("Name")
                    .on_input(|v| m(Msg::AddName(v))),
            )
            .into(),
        );
        items.push(
            with_submit(
                text_field("vpn.example.com", a.gateway.clone())
                    .label("Server")
                    .on_input(|v| m(Msg::AddGateway(v))),
            )
            .into(),
        );
        items.push(
            with_submit(
                text_field("", a.user.clone())
                    .label("User name")
                    .on_input(|v| m(Msg::AddUser(v))),
            )
            .into(),
        );
        items.push(
            with_submit(
                text_field("", a.pass.expose())
                    .label("Password")
                    .secure(true)
                    .on_input(|v| m(Msg::AddPass(Secret::new(v)))),
            )
            .into(),
        );
        items.push(
            with_submit(
                text_field("", a.psk.expose())
                    .label("Pre-shared key")
                    .optional(true)
                    .secure(true)
                    .helper("Leave it empty if your VPN has none.")
                    .on_input(|v| m(Msg::AddPsk(Secret::new(v)))),
            )
            .into(),
        );
    } else {
        let ext = if a.kind == "openvpn" { "ovpn" } else { "conf" };
        let field = with_submit(
            text_field(format!("work.{ext}"), a.path.clone()).on_input(|v| m(Msg::AddPath(v))),
        );
        let line = row![field, button("Choose…").on_press(m(Msg::AddPick))]
            .spacing(s.space_s)
            .align_y(Alignment::Center);
        items.push(
            ewe::widget::field(line)
                .label("File")
                .helper("The file your VPN provider gave you.")
                .into(),
        );
    }
    if !a.error.is_empty() {
        items.push(error_line(a.error.clone()));
    }
    items.push(helper(if a.l2tp() {
        "The VPN syncs to your other computers. Its password and key never do."
    } else {
        "The first time you connect, it asks for your user name and password once."
    }));
    sheet("Add a VPN")
        .on_close(m(Msg::AddClose))
        .push(form(items))
        .footer(button("Cancel").on_press(m(Msg::AddClose)))
        .footer(
            button(if a.busy { "Adding…" } else { "Add VPN" })
                .primary()
                .on_press_maybe(submit),
        )
}
