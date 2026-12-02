//! Desktop window: a sidebar of pages over the live sensor snapshot, plus the
//! thin overlay strip and the undervolt controls.
//!
//! Nothing here writes to the hardware on its own. The SMU is touched only when
//! the user clicks *Aplicar*, and the automatic revert only ever removes the
//! static mode again.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gpupower;
mod history;
mod hotkey;
mod icons;
mod logger;
mod menu;
mod overlay;
mod pages;
mod park;
mod profiles;
mod screen;
mod theme;
mod tray;
mod undervolt;
mod widgets;

use std::time::{Duration, Instant};

use eframe::egui::{self, RichText, Sense, Vec2};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use ryzen_tune::Tuning;
use sensor_hub::{Snapshot, DEFAULT_INTERVAL};

use gpupower::{GpuPower, PowerAction, PowerUi};
use history::History;
use logger::Logger;
use pages::Page;
use profiles::ProfilesUi;
use tray::Tray;
use undervolt::UndervoltUi;

/// How long a fresh undervolt stays before it is dropped again unless the user
/// confirms it.
const REVERT_AFTER: Duration = Duration::from_secs(15);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([860.0, 620.0])
            .with_min_inner_size([640.0, 420.0])
            .with_transparent(true)
            .with_title("Monitor de hardware"),
        ..Default::default()
    };
    eframe::run_native(
        "Monitor de hardware",
        options,
        Box::new(|cc| Ok(Box::new(MonitorApp::new(cc)))),
    )
}

/// Which shape the window is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Sidebar, cards, the full window.
    Full,
    /// The thin always-on-top strip.
    Overlay,
}

/// Window flags for each mode: the overlay drops the title bar and floats above
/// everything, the full window is a normal resizable window.
fn apply_mode(ctx: &egui::Context, mode: Mode) {
    // Coming back from the taskbar, the window is still minimized; leaving the
    // overlay must not leave a window that is iconified.
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    let (decorations, level, resizable) = match mode {
        Mode::Full => (
            true,
            egui::viewport::WindowLevel::Normal,
            true,
        ),
        Mode::Overlay => (
            false,
            egui::viewport::WindowLevel::AlwaysOnTop,
            false,
        ),
    };
    // The strip is the drag handle, so it has to receive the mouse even though
    // it floats over a game.
    ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(decorations));
    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(resizable));
    if mode == Mode::Full {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(860.0, 620.0)));
    }
}

struct MonitorApp {
    snapshots: std::sync::mpsc::Receiver<Snapshot>,
    latest: Option<Snapshot>,
    updated_at: Option<Instant>,
    sampler_stopped: bool,
    /// `None` when the SMU is unreachable, which is the unelevated case.
    tuning: Option<Tuning>,
    undervolt: UndervoltUi,
    /// NVML handle for the power ceiling; needs no elevation.
    gpu_power: GpuPower,
    power: PowerUi,
    /// Saved clock, voltage and power combinations.
    profiles: ProfilesUi,
    history: History,
    /// The CSV record, off until the switch on the Config page is on.
    logger: Logger,
    page: Page,
    mode: Mode,
    /// Last mode pushed to the window; the commands are only sent on a change.
    mode_applied: Option<Mode>,
    /// When set, dragging the strip no longer moves the window.
    overlay_locked: bool,
    /// Combination that opens and closes the overlay.
    combo: hotkey::Combo,
    /// `true` while the next key press becomes the combination.
    capturing: bool,
    /// Raw OS window handle, for keeping the overlay on its monitor.
    window: isize,
    hotkeys: hotkey::Hotkeys,
    /// The notification-area icon; closing the window hides to it.
    tray: Tray,
    /// Set when the tray menu asked for a real exit.
    quitting: bool,
    /// `true` while the window sits in the tray instead of on screen.
    hidden: bool,
}

impl MonitorApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        // The overlay bounds check is done on the OS window, which needs the
        // handle; a platform without one simply skips the check.
        let window = cc
            .window_handle()
            .ok()
            .and_then(|handle| match handle.as_raw() {
                RawWindowHandle::Win32(win) => Some(win.hwnd.get()),
                _ => None,
            })
            .unwrap_or(0);
        let combo = hotkey::load();
        let gpu_power = GpuPower::open();
        let power = PowerUi {
            watts: gpu_power.default_watts().unwrap_or(70),
            ..PowerUi::default()
        };
        Self {
            snapshots: sensor_hub::spawn(DEFAULT_INTERVAL),
            latest: None,
            updated_at: None,
            sampler_stopped: false,
            tuning: Tuning::open().ok(),
            undervolt: UndervoltUi::default(),
            gpu_power,
            power,
            profiles: ProfilesUi {
                items: profiles::load(),
                ..ProfilesUi::default()
            },
            history: History::default(),
            logger: Logger::new(),
            page: Page::Dashboard,
            mode: Mode::Full,
            mode_applied: None,
            overlay_locked: false,
            combo,
            capturing: false,
            window,
            hotkeys: hotkey::Hotkeys::spawn(combo),
            tray: Tray::spawn(window),
            quitting: false,
            hidden: false,
        }
    }

    /// Drain every snapshot that arrived since the last frame; only the newest
    /// matters, so older ones are dropped.
    fn pump(&mut self) {
        loop {
            match self.snapshots.try_recv() {
                Ok(snapshot) => {
                    // One reading per sample: the ring stays at a steady rate
                    // whatever the frame rate is doing.
                    self.history.push(&snapshot);
                    self.logger.record(&snapshot);
                    self.latest = Some(snapshot);
                    self.updated_at = Some(Instant::now());
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.sampler_stopped = true;
                    break;
                }
            }
        }
    }

    /// Measured clock and temperature, for the overlay header.
    fn elevated(&self) -> bool {
        self.tuning.is_some()
    }
}

/// Drops the static mode once its grace period is over.
fn revert_if_due(tuning: Option<&Tuning>, state: &mut UndervoltUi) {
    let Some(deadline) = state.revert_at else {
        return;
    };
    if Instant::now() < deadline {
        return;
    }
    state.revert_at = None;
    state.applied = None;
    match tuning {
        Some(tuning) => {
            let _ = tuning.reset();
            state.message = Some(("Voltou ao normal: o modo estático foi desligado.".to_owned(), true));
        }
        None => {
            state.message = Some(("Sem administrador: nada foi desligado.".to_owned(), false));
        }
    }
}

/// Runs whatever the undervolt card asked for.
fn apply_action(action: Option<undervolt::UndervoltAction>, tuning: Option<&Tuning>, state: &mut UndervoltUi) {
    use undervolt::UndervoltAction;
    let Some(action) = action else {
        return;
    };
    let Some(tuning) = tuning else {
        state.message = Some((
            "Sem administrador: não é possível aplicar o undervolt.".to_owned(),
            false,
        ));
        return;
    };
    match action {
        UndervoltAction::Apply {
            clock_mhz,
            millivolts,
        } => match tuning.apply_static(clock_mhz, millivolts) {
            Ok(()) => {
                state.applied = Some((clock_mhz, millivolts));
                state.revert_at = Some(Instant::now() + REVERT_AFTER);
                state.message = Some((
                    format!(
                        "Aplicado: {clock_mhz} MHz a {} V. Clique em Manter para confirmar.",
                        undervolt::volts(millivolts)
                    ),
                    true,
                ));
            }
            Err(error) => {
                state.applied = None;
                state.revert_at = None;
                state.message = Some((format!("Falhou: {error}"), false));
            }
        },
        UndervoltAction::Keep => {
            state.revert_at = None;
            state.message = Some(("Perfil mantido até você restaurar ou fechar o app.".to_owned(), true));
        }
        UndervoltAction::Reset => match tuning.reset() {
            Ok(()) => {
                state.applied = None;
                state.revert_at = None;
                state.message = Some(("Modo estático desligado.".to_owned(), true));
            }
            Err(error) => {
                state.message = Some((format!("Falhou ao restaurar: {error}"), false));
            }
        },
    }
}

/// Drops the power ceiling once its grace period is over.
fn revert_power_if_due(power: &GpuPower, state: &mut PowerUi) {
    let Some(deadline) = state.revert_at else {
        return;
    };
    if Instant::now() < deadline {
        return;
    }
    state.revert_at = None;
    state.applied = None;
    state.message = Some(match power.restore() {
        Ok(()) => ("Voltou ao normal: o limite de fábrica está de volta.".to_owned(), true),
        Err(error) => (format!("Não deu para restaurar: {error}"), false),
    });
}

/// Runs whatever the power card asked for.
fn apply_power(action: Option<PowerAction>, power: &GpuPower, state: &mut PowerUi) {
    let Some(action) = action else {
        return;
    };
    match action {
        PowerAction::Apply { watts } => match power.set_watts(watts) {
            Ok(()) => {
                state.applied = Some(watts);
                state.revert_at = Some(Instant::now() + REVERT_AFTER);
                state.message = Some((
                    format!("Aplicado: {watts} W. Clique em Manter para confirmar."),
                    true,
                ));
            }
            Err(error) => {
                state.applied = None;
                state.revert_at = None;
                state.message = Some((format!("Falhou: {error}"), false));
            }
        },
        PowerAction::Keep => {
            state.revert_at = None;
            state.message = Some(("Limite mantido até você restaurar ou fechar o app.".to_owned(), true));
        }
        PowerAction::Reset => match power.restore() {
            Ok(()) => {
                state.applied = None;
                state.revert_at = None;
                state.message = Some(("Limite de fábrica de volta.".to_owned(), true));
            }
            Err(error) => {
                state.message = Some((format!("Falhou ao restaurar: {error}"), false));
            }
        },
    }
}

/// Runs whatever the profile card asked for. Saving only records the values the
/// two tuning cards are showing; applying asks the same writes a click on
/// *Aplicar* would, with the same 15-second countdown.
fn apply_profile(
    action: profiles::ProfileAction,
    tuning: Option<&Tuning>,
    power: &GpuPower,
    undervolt: &mut UndervoltUi,
    power_ui: &mut PowerUi,
    state: &mut ProfilesUi,
) {
    use profiles::ProfileAction;
    match action {
        ProfileAction::Save => {
            let name = state.name.trim().to_owned();
            if name.is_empty() {
                state.message = Some(("Dê um nome ao perfil antes de salvar.".to_owned(), false));
                return;
            }
            let watts = power.available().then_some(power_ui.watts);
            let profile = profiles::Profile {
                name,
                clock_mhz: undervolt.clock_mhz,
                millivolts: undervolt.millivolts,
                watts,
            };
            let summary = profile.summary();
            profiles::upsert(&mut state.items, profile);
            profiles::save(&state.items);
            state.name.clear();
            state.message = Some((format!("Salvo: {summary}"), true));
        }
        ProfileAction::Delete(index) => {
            if index >= state.items.len() {
                return;
            }
            let name = state.items[index].name.clone();
            profiles::remove(&mut state.items, index);
            profiles::save(&state.items);
            state.message = Some((format!("Perfil '{name}' apagado."), true));
        }
        ProfileAction::Apply(index) => {
            let Some(profile) = state.items.get(index).cloned() else {
                return;
            };
            let mut applied = false;
            let mut failed = false;

            match tuning {
                Some(tuning) => match tuning.apply_static(profile.clock_mhz, profile.millivolts) {
                    Ok(()) => {
                        undervolt.clock_mhz = profile.clock_mhz;
                        undervolt.millivolts = profile.millivolts;
                        undervolt.applied = Some((profile.clock_mhz, profile.millivolts));
                        undervolt.revert_at = Some(Instant::now() + REVERT_AFTER);
                        applied = true;
                    }
                    Err(error) => {
                        undervolt.message = Some((format!("Falhou: {error}"), false));
                        failed = true;
                    }
                },
                None => {
                    undervolt.message = Some((
                        "Sem administrador: não é possível aplicar o undervolt.".to_owned(),
                        false,
                    ));
                    failed = true;
                }
            }

            if let Some(watts) = profile.watts {
                if power.available() {
                    match power.set_watts(watts) {
                        Ok(()) => {
                            power_ui.watts = watts;
                            power_ui.applied = Some(watts);
                            power_ui.revert_at = Some(Instant::now() + REVERT_AFTER);
                            applied = true;
                        }
                        Err(error) => {
                            power_ui.message = Some((format!("Falhou: {error}"), false));
                            failed = true;
                        }
                    }
                }
            }

            state.message = Some(match (applied, failed) {
                (true, true) => (
                    format!("Perfil '{}' aplicado em parte.", profile.name),
                    false,
                ),
                (true, false) => (
                    format!(
                        "Perfil '{}' aplicado. Clique em Manter nos cartões para confirmar.",
                        profile.name
                    ),
                    true,
                ),
                _ => (format!("Perfil '{}' não foi aplicado.", profile.name), false),
            });
        }
    }
}

/// The icon a sidebar entry shows.
fn page_icon(page: Page) -> icons::Icon {
    match page {
        Page::Dashboard => icons::Icon::Dashboard,
        Page::Cpu => icons::Icon::Cpu,
        Page::Gpu => icons::Icon::Monitor,
        Page::Profiles => icons::Icon::Bookmark,
        Page::Memory => icons::Icon::Memory,
        Page::History => icons::Icon::Chart,
        Page::Settings => icons::Icon::Settings,
        Page::About => icons::Icon::Info,
    }
}

/// One sidebar entry. Returns true when it was clicked.
///
/// Every row wears a little of its page colour, so the list is readable at a
/// glance and the selected row is the same shape, only louder.
fn nav_item(ui: &mut egui::Ui, page: Page, selected: bool) -> bool {
    let height = 34.0;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let hovered = response.hovered();
    let accent = page.accent();
    let painter = ui.painter();
    let radius = egui::CornerRadius::same(theme::RADIUS);

    let (fill, edge) = if selected {
        (
            theme::tinted(accent, theme::TINT_ON),
            Some(theme::blend(theme::BORDER, accent, theme::EDGE_ON)),
        )
    } else if hovered {
        (
            theme::tinted(accent, theme::TINT_HOVER),
            Some(theme::blend(theme::BORDER, accent, theme::EDGE_HOVER)),
        )
    } else {
        (theme::tinted(accent, theme::TINT_REST), None)
    };
    painter.rect_filled(rect, radius, fill);
    if let Some(edge) = edge {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0_f32, edge),
            egui::StrokeKind::Inside,
        );
    }

    let text_color = if selected {
        theme::TEXT
    } else if hovered {
        theme::blend(theme::MUTED, theme::TEXT, 0.5)
    } else {
        theme::MUTED
    };
    let icon_color = if selected {
        accent
    } else {
        theme::blend(theme::FAINT, accent, if hovered { 0.7 } else { 0.45 })
    };
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 19.0, rect.center().y),
        Vec2::splat(16.0),
    );
    icons::paint(painter, page_icon(page), icon_rect, icon_color);
    painter.text(
        rect.left_center() + Vec2::new(36.0, 0.0),
        egui::Align2::LEFT_CENTER,
        page.label(),
        egui::FontId::proportional(13.0),
        text_color,
    );
    if selected {
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 3.0, rect.center().y - 9.0),
            Vec2::new(3.0, 18.0),
        );
        painter.rect_filled(bar, egui::CornerRadius::same(2), accent);
    }
    response.clicked()
}

impl eframe::App for MonitorApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // The strip floats over a game; the window behind it must be see-through.
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump();

        if ctx.input(|input| input.viewport().close_requested()) {
            if self.quitting || !self.tray.available() {
                // Leaving the app must not leave the CPU pinned to a static
                // clock or the board held at a limit the driver would
                // otherwise forget.
                if let Some(tuning) = &self.tuning {
                    let _ = tuning.reset();
                }
                if self.power.applied.is_some() {
                    let _ = self.gpu_power.restore();
                }
            } else {
                // There is an icon to come back from, so closing only parks the
                // window; the app keeps reading the sensors either way.
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if park::park(self.window) {
                    self.hidden = true;
                }
            }
        }

        // Minimising parks the window in the tray as well: the icon is the way
        // back to the window or to the overlay.
        if !self.quitting
            && !self.hidden
            && !self.capturing
            && ctx.input(|input| input.viewport().minimized).unwrap_or(false)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            if park::park(self.window) {
                self.hidden = true;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(500));

        // Picking a new hotkey swallows the presses it needs; the old
        // combination must not also flip the mode while that is happening.
        let hotkey_pressed = self.hotkeys.pressed();
        if hotkey_pressed && !self.capturing {
            // The shortcut also brings the window back when it is in the tray.
            if self.hidden {
                park::restore(self.window);
                self.hidden = false;
            }
            self.mode = match self.mode {
                Mode::Full => Mode::Overlay,
                Mode::Overlay => Mode::Full,
            };
        }

        match capture(ctx, self.capturing) {
            Capture::Idle => {}
            Capture::Cancelled => self.capturing = false,
            Capture::Pressed(combo) => {
                self.combo = combo;
                self.capturing = false;
                self.hotkeys.set_combo(combo);
                hotkey::save(combo);
            }
        }

        // The tray menu asks for the same moves the hotkey does.
        match self.tray.command() {
            Some(tray::Command::Show) => {
                park::restore(self.window);
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.hidden = false;
                self.mode = Mode::Full;
            }
            Some(tray::Command::ToggleOverlay) => {
                park::restore(self.window);
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.hidden = false;
                self.mode = match self.mode {
                    Mode::Full => Mode::Overlay,
                    Mode::Overlay => Mode::Full,
                };
            }
            Some(tray::Command::Quit) => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }

        if self.mode_applied != Some(self.mode) {
            apply_mode(ctx, self.mode);
            self.mode_applied = Some(self.mode);
        }
        let overlay_ready = self.hotkeys.registered();

        // The auto-revert timers keep counting in overlay mode too.
        revert_if_due(self.tuning.as_ref(), &mut self.undervolt);
        revert_power_if_due(&self.gpu_power, &mut self.power);

        if self.mode == Mode::Overlay {
            let (size, action) = overlay::bar(ctx, self.latest.as_ref(), self.overlay_locked);
            match action {
                // The menu is the shell's own, so it can extend past the strip.
                Some(overlay::Action::OpenMenu) => {
                    if let Some(picked) = menu::show(self.overlay_locked) {
                        match picked {
                            overlay::Action::ToggleLock => {
                                self.overlay_locked = !self.overlay_locked;
                            }
                            overlay::Action::ShowWindow => self.mode = Mode::Full,
                            overlay::Action::OpenMenu => {}
                        }
                    }
                }
                Some(overlay::Action::ToggleLock) => self.overlay_locked = !self.overlay_locked,
                Some(overlay::Action::ShowWindow) => self.mode = Mode::Full,
                None => {}
            }
            // Compare against the window's real size, not a remembered value:
            // entering the overlay from the full window leaves the window at its
            // old size, and a cached value that happens to match would skip the
            // resize and leave a large unpainted area.
            let current = ctx.input(|input| input.viewport().inner_rect.map(|rect| rect.size()));
            let off = |actual: f32, wanted: f32| (actual - wanted).abs() > 1.0;
            let needs_resize = match current {
                Some(current) => off(current.x, size.x) || off(current.y, size.y),
                None => true,
            };
            if needs_resize {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
            // The strip may not be dragged off the monitor: the OS window is
            // pushed back inside its edge once the drag has passed it.
            screen::clamp_to_monitor(self.window);
            return;
        }

        let mut pending_outcomes = Vec::new();
        let mut pending_mode = None;

        egui::SidePanel::left("nav")
            .exact_width(184.0)
            .resizable(false)
            .frame(egui::Frame::default().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(10, 12)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 6.0), Sense::hover());
                    ui.painter().rect_filled(rect, 3.0, theme::CPU);
                    ui.label(RichText::new("Monitor").size(14.0).strong().color(theme::TEXT));
                });
                ui.label(RichText::new("hardware em tempo real").size(10.5).color(theme::FAINT));
                ui.add_space(12.0);
                for page in Page::ALL {
                    if nav_item(ui, page, self.page == page) {
                        self.page = page;
                    }
                    ui.add_space(2.0);
                }
                // Right under the list: the two overlay buttons side by side
                // span the width of a single sidebar item.
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let gap = ui.spacing().item_spacing.x;
                    let width = ((ui.available_width() - gap) / 2.0).max(24.0);
                    let size = Vec2::new(width, 40.0);
                    if icons::icon_button(ui, icons::Icon::Eye, theme::GPU, size, overlay_ready)
                        .on_hover_text("Mostrar overlay")
                        .clicked()
                    {
                        pending_mode = Some(Mode::Overlay);
                    }
                    if icons::icon_button(ui, icons::Icon::EyeOff, theme::RAM, size, true)
                        .on_hover_text("Ocultar overlay")
                        .clicked()
                    {
                        pending_mode = Some(Mode::Full);
                    }
                });
                // Without a registered hotkey the strip has one way back
                // (its right-click menu), so entering it is offered only
                // when the hotkey works.
                if !overlay_ready {
                    ui.add_space(4.0);
                    ui.label(RichText::new("atalho ocupado").size(10.5).color(theme::CPU));
                }
                // The version stays pinned to the foot of the sidebar.
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new("v0.1.0 · MIT").size(10.5).color(theme::FAINT));
                });
            });

        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::default().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(16, 10)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(self.page.label())
                                .size(16.0)
                                .strong()
                                .color(theme::TEXT),
                        );
                        ui.label(
                            RichText::new(self.page.subtitle())
                                .size(11.0)
                                .color(theme::MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !overlay_ready {
                            ui.label(
                                RichText::new("atalho ocupado")
                                    .size(11.0)
                                    .color(theme::CPU),
                            );
                        }
                        ui.label(
                            RichText::new(format!("atalho: {}", self.combo.label()))
                                .size(11.0)
                                .color(theme::FAINT),
                        );
                        let (label, color) = if self.elevated() {
                            ("administrador", theme::GPU)
                        } else {
                            ("sem administrador", theme::CPU)
                        };
                        widgets::pill(ui, label, color);
                        ui.label(
                            RichText::new(updated(self.updated_at))
                                .size(11.0)
                                .color(theme::FAINT),
                        );
                    });
                });
            });

        let elevated = self.elevated();
        let tuning_available = self.tuning.is_some();

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(16)))
            .show(ctx, |ui| {
                if self.sampler_stopped {
                    widgets::note(
                        ui,
                        "A leitura de sensores parou. Feche e abra o programa de novo.",
                    );
                    ui.add_space(8.0);
                }
                // Pin the content to the viewport width. Without this, one wide
                // row makes the scroll area scroll sideways and every
                // right-aligned value ends up past the window edge.
                let content_width = ui.available_width();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(content_width);
                        if self.latest.is_none() {
                            ui.label(
                                RichText::new("Lendo sensores...")
                                    .size(13.0)
                                    .color(theme::MUTED),
                            );
                            return;
                        }
                        let log_file = self.logger.summary();
                        pending_outcomes = pages::show(
                            ui,
                            self.page,
                            self.latest.as_ref(),
                            &self.history,
                            &mut self.undervolt,
                            &mut self.power,
                            &mut self.profiles,
                            &mut pages::Settings {
                                combo: &mut self.combo,
                                capturing: &mut self.capturing,
                                locked: &mut self.overlay_locked,
                                logging: self.logger.enabled_mut(),
                                log_file,
                                registered: overlay_ready,
                            },
                            tuning_available,
                            self.gpu_power.available(),
                            elevated,
                            &[],
                        );
                    });
            });

        if let Some(mode) = pending_mode {
            self.mode = mode;
        }
        for outcome in pending_outcomes {
            match outcome {
                pages::Outcome::Undervolt(action) => {
                    apply_action(Some(action), self.tuning.as_ref(), &mut self.undervolt);
                }
                pages::Outcome::Power(action) => {
                    apply_power(Some(action), &self.gpu_power, &mut self.power);
                }
                pages::Outcome::Profile(action) => {
                    apply_profile(
                        action,
                        self.tuning.as_ref(),
                        &self.gpu_power,
                        &mut self.undervolt,
                        &mut self.power,
                        &mut self.profiles,
                    );
                }
                pages::Outcome::OpenLogFolder => {
                    if let Some(folder) = self.logger.folder() {
                        open_folder(&folder);
                    }
                }
                pages::Outcome::ResetCombo => {
                    self.combo = hotkey::Combo::DEFAULT;
                    self.capturing = false;
                    self.hotkeys.set_combo(self.combo);
                    hotkey::save(self.combo);
                }
            }
        }

        self.logger.flush();
    }
}

/// Shows `folder` in Explorer; a failure to launch is ignored.
fn open_folder(folder: &std::path::Path) {
    let _ = std::process::Command::new("explorer").arg(folder).spawn();
}

/// What a frame's key presses mean while the user is picking a hotkey.
enum Capture {
    /// Nothing is being picked, or nothing relevant was pressed.
    Idle,
    /// The user pressed Esc.
    Cancelled,
    /// The user picked a combination.
    Pressed(hotkey::Combo),
}

/// Reads the next key press as a hotkey combination.
fn capture(ctx: &egui::Context, active: bool) -> Capture {
    if !active {
        return Capture::Idle;
    }
    let mut result = Capture::Idle;
    ctx.input(|input| {
        for event in &input.events {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if *key == egui::Key::Escape {
                result = Capture::Cancelled;
                break;
            }
            let picked = hotkey::combo_from_egui(*key, modifiers.ctrl, modifiers.alt, modifiers.shift);
            if let Some(combo) = picked {
                result = Capture::Pressed(combo);
                break;
            }
        }
    });
    result
}

/// "atualizado agora" or how long ago the last sample arrived.
fn updated(at: Option<Instant>) -> String {
    let Some(at) = at else {
        return "aguardando".to_owned();
    };
    let seconds = at.elapsed().as_secs();
    if seconds < 2 {
        "atualizado agora".to_owned()
    } else {
        format!("atualizado há {seconds} s")
    }
}
