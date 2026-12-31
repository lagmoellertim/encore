//! The kit's dialogs over any screen: `ConfirmDialog` (one sentence, the danger action and Cancel) and `TextPrompt`
//! (a line of text, typed on the keyboard or with the pad's letter grid). While one is open it has the input.

use crate::app::EncoreApp;
use crate::design::assets::AssetBank;
use crate::design::kit::MouseEnter;
use crate::design::kit::{glyph_el, hint_el, ringed_button, stage_grain, ButtonKind, GlyphKind};
use crate::design::motion;
use crate::design::stage::{stage_h, stage_w, StageMetrics};
use crate::design::tokens::{self, body, display_tracked, hexa, lh, R_CARD, R_L};
use crate::input::{Direction, InputDevice, InputState, SemanticAction};
use rune::{col, el, row, text, BackdropBlur, ColorMatrix, Cursor, El, SecretInput, TextEdit};
use std::cell::Cell;
use std::rc::Rc;

/// The field's key, for focusing it.
pub const FIELD: &str = "dialog_field";
pub const LETTERS: usize = 26;
const WIDE: [&str; 3] = ["Space", "Delete", "Done"];
const COLS: usize = 7;

#[allow(clippy::large_enum_variant)] // one at a time
pub enum Dialog {
    Confirm {
        message: String,
        note: Option<&'static str>,
        confirm_label: String,
        cancel_label: &'static str,
        /// `ConfirmDialog`: the main answer is a danger; otherwise (`ChoiceDialog`) it is ivory.
        danger: bool,
        /// The main answer has the focus (it starts on Cancel).
        on_confirm: bool,
        act: Rc<dyn Fn(&mut EncoreApp)>,
    },
    Prompt {
        title: String,
        placeholder: String,
        edit: TextEdit,
        max: usize,
        /// `TextEntryCard`: the raw text counts, also an empty one.
        entry: Option<Entry>,
        /// The letter grid's focus (pads).
        at: usize,
        done: Rc<dyn Fn(&mut EncoreApp, String)>,
    },
}

impl Dialog {
    /// Everything a move can change here.
    pub fn mark(&self) -> String {
        match self {
            Dialog::Confirm { on_confirm, .. } => format!("{on_confirm}"),
            Dialog::Prompt { at, .. } => format!("{at}"),
        }
    }
}

/// What a `TextEntryCard` asks for.
#[derive(Clone)]
pub struct Entry {
    pub overline: String,
    pub title: String,
    pub placeholder: String,
    pub note: Option<&'static str>,
    pub secret: bool,
}

/// `TextEntryCard`: one text or password field; the keyboard only.
pub fn text_entry(
    app: &mut EncoreApp,
    entry: Entry,
    initial: &str,
    done: impl Fn(&mut EncoreApp, String) + 'static,
) {
    app.secret = SecretInput::empty();
    app.dialog = Some(Dialog::Prompt {
        title: entry.title.clone(),
        placeholder: entry.placeholder.clone(),
        edit: TextEdit::new(initial),
        max: usize::MAX,
        entry: Some(entry),
        at: 0,
        done: Rc::new(done),
    });
    app.focus_field = Some(FIELD);
}

/// `ChoiceDialog`: a question with an ivory main answer and a quiet other one.
pub fn choice(
    app: &mut EncoreApp,
    message: impl Into<String>,
    note: Option<&'static str>,
    confirm_label: &str,
    cancel_label: &'static str,
    act: impl Fn(&mut EncoreApp) + 'static,
) {
    app.dialog = Some(Dialog::Confirm {
        message: message.into(),
        note,
        confirm_label: confirm_label.into(),
        cancel_label,
        danger: false,
        on_confirm: false,
        act: Rc::new(act),
    });
}

pub fn confirm(
    app: &mut EncoreApp,
    message: impl Into<String>,
    confirm_label: &str,
    act: impl Fn(&mut EncoreApp) + 'static,
) {
    app.dialog = Some(Dialog::Confirm {
        message: message.into(),
        note: None,
        confirm_label: confirm_label.into(),
        cancel_label: "Cancel",
        danger: true,
        on_confirm: false,
        act: Rc::new(act),
    });
}

pub fn prompt(
    app: &mut EncoreApp,
    title: &str,
    placeholder: &str,
    initial: &str,
    done: impl Fn(&mut EncoreApp, String) + 'static,
) {
    let mut edit = TextEdit::new(initial);
    // The suggestion is selected, so typing replaces it
    edit.set_selection(0, initial.len());
    app.dialog = Some(Dialog::Prompt {
        title: title.into(),
        placeholder: placeholder.into(),
        edit,
        max: 40,
        entry: None,
        at: 0,
        done: Rc::new(done),
    });
    app.focus_field = Some(FIELD);
}

fn finish(app: &mut EncoreApp, yes: bool) {
    match app.dialog.take() {
        Some(Dialog::Confirm { act, .. }) if yes => act(app),
        Some(Dialog::Prompt {
            edit,
            done,
            entry: Some(e),
            ..
        }) if yes => {
            let value = if e.secret {
                std::mem::take(&mut app.secret).expose_secret(str::to_string)
            } else {
                edit.text.clone()
            };
            done(app, value);
        }
        Some(Dialog::Prompt {
            edit,
            done,
            title,
            placeholder,
            max,
            entry,
            at,
        }) if yes => {
            let value = edit.text.split_whitespace().collect::<Vec<_>>().join(" ");
            if value.is_empty() {
                // An empty text doesn't finish
                app.dialog = Some(Dialog::Prompt {
                    edit,
                    done,
                    title,
                    placeholder,
                    max,
                    entry,
                    at,
                });
            } else {
                done(app, value);
            }
        }
        _ => {}
    }
}

/// A step through the letter grid (`OnScreenKeyboard`).
pub fn move_letters(k: usize, d: Direction) -> usize {
    let wide = k >= LETTERS;
    match d {
        Direction::Left => k.saturating_sub(1),
        Direction::Right => (k + 1).min(LETTERS + WIDE.len() - 1),
        Direction::Up if wide => (LETTERS - COLS + (k - LETTERS) * 2).min(LETTERS - 1),
        Direction::Up => k.saturating_sub(COLS),
        Direction::Down if wide => k,
        Direction::Down if k + COLS < LETTERS => k + COLS,
        Direction::Down => LETTERS + ((k % COLS) / 3).min(WIDE.len() - 1),
    }
}

/// What a key of the letter grid does to a text of at most `max` characters; false for Done.
pub fn type_letter(edit: &mut TextEdit, k: usize, max: usize) -> bool {
    if k == LETTERS + 2 {
        return false;
    }
    let mut t = edit.text.clone();
    if k == LETTERS + 1 {
        t.pop();
    } else if t.chars().count() < max {
        t.push(if k == LETTERS {
            ' '
        } else {
            (b'A' + k as u8) as char
        });
    }
    *edit = TextEdit::new(t);
    true
}

fn press_key(app: &mut EncoreApp, k: usize) {
    if k == LETTERS + 2 {
        finish(app, true);
        return;
    }
    if let Some(Dialog::Prompt { edit, max, .. }) = &mut app.dialog {
        type_letter(edit, k, *max);
    }
}

/// The dialog's input; whether one was open to take it.
pub fn handle(app: &mut EncoreApp, action: &SemanticAction) -> bool {
    let pad = app.input.glyph_device == InputDevice::Pad
        && !matches!(app.dialog, Some(Dialog::Prompt { entry: Some(_), .. }));
    match &mut app.dialog {
        None => return false,
        Some(Dialog::Confirm { on_confirm, .. }) => match action {
            SemanticAction::Move(d) => *on_confirm = matches!(d, Direction::Left | Direction::Up),
            SemanticAction::Confirm => {
                let yes = *on_confirm;
                finish(app, yes);
            }
            SemanticAction::Back => finish(app, false),
            _ => {}
        },
        Some(Dialog::Prompt { at, .. }) => match action {
            SemanticAction::Back => finish(app, false),
            SemanticAction::Confirm if !pad => finish(app, true),
            SemanticAction::Confirm => {
                let k = *at;
                press_key(app, k);
            }
            SemanticAction::Menu if pad => finish(app, true),
            SemanticAction::Search if pad => press_key(app, LETTERS),
            SemanticAction::Secondary if pad => press_key(app, LETTERS + 1),
            SemanticAction::Move(d) if pad => {
                *at = move_letters(*at, *d);
            }
            _ => {}
        },
    }
    true
}

thread_local! {
    /// The system lets things be blurred: it may ask for less transparency.
    static BLURS: Cell<bool> = const { Cell::new(true) };
}

/// Set by the view before it draws.
pub fn set_blurs(on: bool) {
    BLURS.set(on);
}

/// How much of the screen the veil covers.
const VEIL: f32 = 0.82;

/// The veil's blur, with the stage's colour laid over it. The grain stays out of it: blurred along with the screen it
/// leaves a faint light that shows as blotches, so that light is taken out again. Where the screen is empty this comes
/// out as the plain ground.
fn veil_blur(m: StageMetrics, assets: &AssetBank) -> BackdropBlur {
    let stage = tokens::stage().premul_srgb(1.0);
    let row = |c: usize| {
        let mut row = [0.0; 5];
        row[c] = 1.0 - VEIL;
        row[4] = stage[c] * VEIL - assets.grain_light_mean[c] * (1.0 - VEIL);
        row
    };
    BackdropBlur::new(m.px(18.0)).color_matrix(ColorMatrix::from_rows([
        row(0),
        row(1),
        row(2),
        [0.0, 0.0, 0.0, 1.0, 0.0],
    ]))
}

/// The blurred veil over the screen, the panel in its middle. The stage's grain stays as it is, also while the veil
/// fades: the same sharp specks lie on top.
/// `in_body`: over a kit screen's body, without a hint bar, instead of the whole stage.
pub fn overlay(
    m: StageMetrics,
    assets: &AssetBank,
    in_body: bool,
    panel: El,
    on_backdrop: impl Fn(&mut EncoreApp) + 'static,
) -> El {
    let (veil, at) = if in_body {
        let at = (m.px(96.0), m.px(144.0));
        let veil = el()
            .size(m.px(stage_w() - 192.0), m.px(stage_h() - 144.0 - 44.0))
            .absolute(at.0, at.1);
        (veil, at)
    } else {
        (el().w_full().h_full().absolute(0.0, 0.0), (0.0, 0.0))
    };
    let veil = if BLURS.get() {
        // One layer, not a blur and a fill: each would fade by itself, and the grain would dip on the way
        veil.backdrop_blur(veil_blur(m, assets))
    } else {
        veil.fill(tokens::stage().alpha(VEIL))
    };
    motion::layer(veil.key("overlay"))
        .center()
        .on_press(on_backdrop)
        .child(stage_grain(assets, at))
        .child(motion::arriving(
            m,
            "panel",
            panel.on_press(|_: &mut EncoreApp| {}),
            (0.0, 12.0),
            rune::tok::motion::pair::SETTLE,
        ))
}

/// The panel the name, mic and text prompts share.
pub fn names_panel(m: StageMetrics, title: &str) -> El {
    names_panel_over(m, title, None)
}

fn names_panel_over(m: StageMetrics, title: &str, over: Option<&str>) -> El {
    let p = col()
        .w(m.px(860.0))
        .padding(m.px(40.0))
        .gap(m.px(24.0))
        .radius(m.px(R_CARD))
        .fill(tokens::panel())
        .shadow(m.px(30.0), m.px(70.0), hexa("#000000", 0.55));
    let p = match over {
        Some(o) => p.child(
            text(o.to_uppercase())
                .mb(m.px(-12.0))
                .font(tokens::overline(m.px(13.0)))
                .color(tokens::text_3())
                .nowrap(),
        ),
        None => p,
    };
    p.child(
        text(title)
            .font(display_tracked(m.px(40.0), 800.0, -0.03))
            .color(tokens::ivory()),
    )
}

pub fn render(
    m: StageMetrics,
    assets: &AssetBank,
    input: &InputState,
    d: &Dialog,
    app_secret: &SecretInput,
    in_body: bool,
) -> El {
    let panel = match d {
        Dialog::Confirm {
            message,
            note,
            confirm_label,
            cancel_label,
            danger,
            on_confirm,
            ..
        } => {
            let b = |label: &str, kind: ButtonKind, on: bool, yes: bool| {
                ringed_button(m, input, label, kind, None, on)
                    .flex_basis(0.0)
                    .grow(1.0)
                    .on_mouse_enter(move |a| {
                        if let Some(Dialog::Confirm { on_confirm, .. }) = &mut a.dialog {
                            *on_confirm = yes;
                        }
                    })
                    .on_press(move |a: &mut EncoreApp| finish(a, yes))
            };
            let main = if *danger {
                ButtonKind::Danger
            } else {
                ButtonKind::Primary
            };
            let mut p = col()
                .w(m.px(680.0))
                .padding(m.px(40.0))
                .gap(m.px(28.0))
                .radius(m.px(R_CARD))
                .fill(tokens::raised())
                .child(
                    text(message)
                        .w(m.px(600.0))
                        .wrap()
                        .font(lh(display_tracked(m.px(30.0), 700.0, -0.02), 1.2))
                        .color(tokens::ivory()),
                );
            if let Some(n) = note {
                p = p.child(
                    text(*n)
                        .w(m.px(600.0))
                        .wrap()
                        .mt(m.px(-12.0))
                        .font(lh(body(m.px(20.0), 400.0), 1.5))
                        .color(tokens::text_2()),
                );
            }
            p.child(
                row()
                    .w_full()
                    .gap(m.px(14.0))
                    .child(b(confirm_label, main, *on_confirm, true))
                    .child(b(cancel_label, ButtonKind::Secondary, !*on_confirm, false)),
            )
        }
        Dialog::Prompt {
            title,
            placeholder,
            edit,
            entry,
            at,
            ..
        } => {
            let pad = input.glyph_device == InputDevice::Pad && entry.is_none();
            let secret = entry.as_ref().is_some_and(|e| e.secret);
            let empty = if secret {
                app_secret.is_empty()
            } else {
                edit.text.is_empty()
            };
            let font = display_tracked(m.px(40.0), 800.0, -0.02);
            let ghost = || {
                text(placeholder)
                    .font(font)
                    .color(tokens::text_off())
                    .nowrap()
            };
            let mut field = row()
                .w_full()
                .h(m.px(84.0))
                .px(m.px(28.0))
                .radius(m.px(R_L))
                .fill(tokens::raised())
                .center_y();
            if pad {
                field = field
                    .child(text(&edit.text).font(font).color(tokens::ivory()).nowrap())
                    .child(el().size(m.px(3.0), m.px(44.0)).fill(tokens::ivory()));
                if edit.text.is_empty() {
                    field = field.child(ghost());
                }
            } else {
                if empty {
                    field = field.child(ghost().absolute(m.px(28.0), m.px(12.0)));
                }
                field = if secret {
                    field.child(
                        rune::secret_input(app_secret, font)
                            .key(FIELD)
                            .single_line()
                            .grow(1.0)
                            .color(tokens::ivory())
                            .on_secret_edit(|s: &mut EncoreApp| &mut s.secret)
                            .on_submit(|s: &mut EncoreApp, _tx| finish(s, true)),
                    )
                } else {
                    field.child(
                        rune::text_input(edit, font)
                            .key(FIELD)
                            .single_line()
                            .grow(1.0)
                            .color(tokens::ivory())
                            .on_edit(|s: &mut EncoreApp| match &mut s.dialog {
                                Some(Dialog::Prompt { edit, .. }) => edit,
                                _ => &mut s.spare_edit,
                            })
                            .on_submit(|s: &mut EncoreApp, _tx| finish(s, true)),
                    )
                };
            }
            let mut p = match entry {
                Some(e) => names_panel_over(m, title, Some(&e.overline)).child(field),
                None => names_panel(m, title).child(field),
            };
            if let Some(n) = entry.as_ref().and_then(|e| e.note) {
                p = p.child(crate::screens::settings::notice(m, false, n));
            }
            if pad {
                p = p.child(letter_grid(m, input, *at, press_key));
            }
            let hints = if pad {
                row()
                    .gap(m.px(28.0))
                    .child(hint_el(m, input, &["confirm"], "Type", false))
                    .child(hint_el(m, input, &["menu"], "Done", false))
                    .child(hint_el(m, input, &["back"], "Cancel", false))
            } else {
                row()
                    .gap(m.px(28.0))
                    .child(hint_el(m, input, &[], "Enter Done", false))
                    .child(hint_el(m, input, &["back"], "Cancel", false))
            };
            p.child(hints)
        }
    };
    overlay(m, assets, in_body, panel, |a| finish(a, false))
}

/// `OnScreenKeyboard`: A–Z in rows of seven, then Space, Delete and Done.
pub fn letter_grid(
    m: StageMetrics,
    input: &InputState,
    at: usize,
    press: fn(&mut EncoreApp, usize),
) -> El {
    let key = |k: usize, wide: bool| {
        let on = k == at;
        let fg = if on { tokens::ink() } else { tokens::ivory() };
        let mut c = row()
            .flex_basis(0.0)
            .grow(1.0)
            .h(m.px(if wide { 56.0 } else { 64.0 }))
            .radius(m.px(14.0))
            .gap(m.px(10.0))
            .center()
            .fill(if on {
                tokens::ivory()
            } else {
                tokens::raised()
            })
            .cursor(Cursor::Pointer)
            .on_press(move |a: &mut EncoreApp| press(a, k));
        if wide {
            let act = ["search", "secondary", "menu"][k - LETTERS];
            c = c
                .child(glyph_el(m, input, &[act], GlyphKind::Ring, on, fg))
                .child(
                    text(WIDE[k - LETTERS])
                        .font(body(m.px(17.0), 600.0))
                        .color(fg),
                );
        } else {
            c = c.child(
                text(((b'A' + k as u8) as char).to_string())
                    .font(display_tracked(m.px(26.0), 800.0, 0.0))
                    .color(fg),
            );
        }
        c
    };
    let mut grid = col().w_full().gap(m.px(10.0));
    for r in 0..LETTERS.div_ceil(COLS) {
        let mut line = row().w_full().gap(m.px(10.0));
        for c in 0..COLS {
            let k = r * COLS + c;
            line = line.child(if k < LETTERS {
                key(k, false)
            } else {
                el().flex_basis(0.0).grow(1.0)
            });
        }
        grid = grid.child(line);
    }
    let mut wide = row().w_full().gap(m.px(10.0));
    for k in LETTERS..LETTERS + WIDE.len() {
        wide = wide.child(key(k, true));
    }
    grid.child(wide)
}
