//! Password & Diceware Passphrase Generator modal dialog.

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, RichText, Sense, Slider, Stroke,
    Vec2,
};

use crate::crypto::generator::{
    generate_passphrase, generate_password, PassphraseGeneratorOptions, PasswordGeneratorOptions,
};
use crate::i18n::I18n;
use crate::ui::theme::ResolvedPalette;
use crate::ui::widgets::{primary_button, secondary_button, styled_input};

/// Generator mode tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GeneratorMode {
    #[default]
    Password,
    Passphrase,
}

/// Persistent state of the Generator modal.
#[derive(Debug)]
pub struct GeneratorModalState {
    pub is_open: bool,
    pub apply_to_form: bool,
    pub mode: GeneratorMode,
    pub generated_value: String,
    pub pwd_opts: PasswordGeneratorOptions,
    pub phrase_opts: PassphraseGeneratorOptions,
}

impl Default for GeneratorModalState {
    fn default() -> Self {
        let mut s = Self {
            is_open: false,
            apply_to_form: false,
            mode: GeneratorMode::Password,
            generated_value: String::new(),
            pwd_opts: PasswordGeneratorOptions {
                length: 18,
                uppercase: true,
                lowercase: true,
                numbers: true,
                symbols: true,
                min_numbers: 2,
                min_symbols: 2,
                avoid_ambiguous: false,
            },
            phrase_opts: PassphraseGeneratorOptions {
                num_words: 4,
                word_separator: "-".to_string(),
                capitalize: true,
                include_number: true,
            },
        };
        s.regenerate();
        s
    }
}

impl GeneratorModalState {
    /// Opens the modal and immediately generates a fresh credential.
    pub fn open(&mut self, apply_to_form: bool) {
        self.is_open = true;
        self.apply_to_form = apply_to_form;
        self.regenerate();
    }

    /// Generates a new password or passphrase using the Rust CSPRNG engine.
    pub fn regenerate(&mut self) {
        let result = match self.mode {
            GeneratorMode::Password => generate_password(&self.pwd_opts),
            GeneratorMode::Passphrase => generate_passphrase(&self.phrase_opts),
        };
        if let Ok(val) = result {
            self.generated_value = val;
        }
    }
}

/// Actions emitted by [`show_generator_modal`].
pub enum GeneratorAction {
    None,
    CopyValue(String),
    UsePassword(String),
    Close,
}

/// Renders the Password & Passphrase Generator modal when open.
pub fn show_generator_modal(
    ctx: &egui::Context,
    state: &mut GeneratorModalState,
    i18n: &I18n,
    p: &ResolvedPalette,
) -> GeneratorAction {
    if !state.is_open {
        return GeneratorAction::None;
    }

    let mut action = GeneratorAction::None;

    // Dim backdrop
    egui::Area::new(egui::Id::new("generator_modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(155));
            if resp.clicked() {
                action = GeneratorAction::Close;
            }
        });

    egui::Window::new(i18n.t("generator.title"))
        .id(egui::Id::new("generator_modal_window"))
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(500.0)
        .max_width(500.0)
        .order(egui::Order::Foreground)
        .frame(
            Frame::new()
                .fill(p.panel_bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(p.radius.max(12)))
                .inner_margin(Margin::same(22))
                .shadow(egui::Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_black_alpha(160),
                }),
        )
        .show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(i18n.t("generator.title"))
                            .size(16.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(i18n.t("generator.subtitle"))
                            .small()
                            .color(p.text_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, "X", p).clicked() {
                        action = GeneratorAction::Close;
                    }
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(12.0);

            // Generated Value Preview Box
            Frame::new()
                .fill(p.app_bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(p.radius.saturating_sub(2).max(6)))
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&state.generated_value)
                                    .monospace()
                                    .size(16.0)
                                    .strong()
                                    .color(p.accent_light),
                            )
                            .wrap(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_button(ui, &i18n.t("common.copy"), p).clicked()
                                && !state.generated_value.is_empty()
                            {
                                action = GeneratorAction::CopyValue(state.generated_value.clone());
                            }
                            if secondary_button(ui, &i18n.t("generator.regenerate"), p).clicked() {
                                state.regenerate();
                            }
                        });
                    });
                });

            ui.add_space(12.0);

            // Mode Toggle
            let mut changed = false;
            Frame::new()
                .fill(p.app_bg)
                .corner_radius(CornerRadius::same(p.radius.saturating_sub(3).max(6)))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    let half = (ui.available_width() - 6.0) * 0.5;
                    ui.horizontal(|ui| {
                        for (mode, key) in [
                            (GeneratorMode::Password, "generator.typePassword"),
                            (GeneratorMode::Passphrase, "generator.typePassphrase"),
                        ] {
                            let active = state.mode == mode;
                            let btn = egui::Button::new(RichText::new(i18n.t(key)).strong().color(
                                if active {
                                    Color32::WHITE
                                } else {
                                    p.text_secondary
                                },
                            ))
                            .min_size(Vec2::new(half, 28.0))
                            .fill(if active {
                                p.accent_primary
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE);
                            if ui.add(btn).clicked() && !active {
                                state.mode = mode;
                                changed = true;
                            }
                        }
                    });
                });

            ui.add_space(12.0);

            match state.mode {
                GeneratorMode::Password => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(i18n.t("generator.length")).color(p.text_secondary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(state.pwd_opts.length.to_string())
                                    .monospace()
                                    .strong()
                                    .color(p.accent_light),
                            );
                        });
                    });
                    if ui
                        .add(Slider::new(&mut state.pwd_opts.length, 5..=64).show_value(false))
                        .changed()
                    {
                        changed = true;
                    }

                    ui.add_space(8.0);
                    ui.columns(2, |cols| {
                        if cols[0]
                            .checkbox(&mut state.pwd_opts.uppercase, i18n.t("generator.uppercase"))
                            .changed()
                        {
                            changed = true;
                        }
                        if cols[0]
                            .checkbox(&mut state.pwd_opts.numbers, i18n.t("generator.numbers"))
                            .changed()
                        {
                            changed = true;
                        }
                        if cols[1]
                            .checkbox(&mut state.pwd_opts.lowercase, i18n.t("generator.lowercase"))
                            .changed()
                        {
                            changed = true;
                        }
                        if cols[1]
                            .checkbox(&mut state.pwd_opts.symbols, i18n.t("generator.symbols"))
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    ui.add_space(4.0);
                    if ui
                        .checkbox(
                            &mut state.pwd_opts.avoid_ambiguous,
                            i18n.t("generator.avoidAmbiguous"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                }
                GeneratorMode::Passphrase => {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n.t("generator.numWords")).color(p.text_secondary),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(state.phrase_opts.num_words.to_string())
                                    .monospace()
                                    .strong()
                                    .color(p.accent_light),
                            );
                        });
                    });
                    if ui
                        .add(
                            Slider::new(&mut state.phrase_opts.num_words, 3..=12).show_value(false),
                        )
                        .changed()
                    {
                        changed = true;
                    }

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n.t("generator.wordSeparator"))
                                .color(p.text_secondary),
                        );
                        if ui
                            .add(
                                styled_input(&mut state.phrase_opts.word_separator, p)
                                    .desired_width(64.0)
                                    .char_limit(3),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });

                    ui.add_space(6.0);
                    if ui
                        .checkbox(
                            &mut state.phrase_opts.capitalize,
                            i18n.t("generator.capitalize"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut state.phrase_opts.include_number,
                            i18n.t("generator.includeNumber"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                }
            }

            if changed {
                state.regenerate();
            }

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(10.0);

            // Footer
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if state.apply_to_form
                    && primary_button(ui, &i18n.t("generator.usePassword"), p, true).clicked()
                    && !state.generated_value.is_empty()
                {
                    action = GeneratorAction::UsePassword(state.generated_value.clone());
                }
                if secondary_button(ui, &i18n.t("generator.copyPassword"), p).clicked()
                    && !state.generated_value.is_empty()
                {
                    action = GeneratorAction::CopyValue(state.generated_value.clone());
                }
                if secondary_button(ui, &i18n.t("common.close"), p).clicked() {
                    action = GeneratorAction::Close;
                }
            });
        });

    action
}
