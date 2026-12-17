mod hud;
mod panels;
mod thumbs;
use crate::{Game, game::Page};
use bevy::prelude::{AppExit, EventWriter, Local, ResMut};
use bevy_egui::{EguiContexts, egui::*};
use simulacion::{
    catalog::{CATEGORIES, Entry, filtered},
    settings::Action,
};
use thumbs::Thumbnails;

const BLACK: Color32 = Color32::from_rgb(11, 20, 29);
const SHELL: Color32 = Color32::from_rgb(18, 31, 42);
const CARD: Color32 = Color32::from_rgb(31, 48, 61);
const BORDER: Color32 = Color32::from_rgb(54, 75, 88);
const LIT: Color32 = Color32::from_rgb(248, 249, 235);
const SOFT: Color32 = Color32::from_rgb(170, 192, 204);
const GOLD: Color32 = Color32::from_rgb(255, 181, 68);
const AQUA: Color32 = Color32::from_rgb(76, 226, 202);
const CORAL: Color32 = Color32::from_rgb(255, 127, 103);

fn style(ctx: &Context) {
    let mut v = Visuals::dark();
    v.window_fill = SHELL;
    v.panel_fill = BLACK;
    v.extreme_bg_color = BLACK;
    v.faint_bg_color = CARD;
    v.override_text_color = Some(LIT);
    v.selection.bg_fill = Color32::from_rgb(23, 99, 101);
    v.selection.stroke = Stroke::new(1f32, AQUA);
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.hovered.bg_fill = BORDER;
    v.widgets.hovered.weak_bg_fill = BORDER;
    v.widgets.hovered.bg_stroke = Stroke::new(1f32, AQUA);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 7.);
        s.spacing.button_padding = vec2(10., 6.);
        s.spacing.interact_size.y = 27.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(23.));
    });
}

fn label(p: &Painter, at: Pos2, align: Align2, text: impl ToString, size: f32, color: Color32) {
    p.text(at, align, text, FontId::proportional(size), color);
}

fn mono(p: &Painter, at: Pos2, align: Align2, text: impl ToString, size: f32, color: Color32) {
    p.text(at, align, text, FontId::monospace(size), color);
}

fn button(ui: &mut Ui, text: impl ToString, color: Color32) -> bool {
    ui.add(Button::new(RichText::new(text.to_string()).strong().color(BLACK)).fill(color))
        .clicked()
}

fn region(ui: &mut Ui, id: &str, rect: Rect, add: impl FnOnce(&mut Ui)) {
    let mut sub = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    sub.set_clip_rect(rect);
    add(&mut sub);
}

fn mark(p: &Painter, pos: Pos2, size: f32) {
    p.rect_filled(Rect::from_min_size(pos, Vec2::splat(size)), 4, GOLD);
    let at = |x: f32, y: f32| pos + vec2(x, y) * size;
    let stroke = Stroke::new(0.078 * size, BLACK);
    p.line_segment([at(0.5, 0.18), at(0.5, 0.69)], stroke);
    p.line_segment([at(0.28, 0.36), at(0.72, 0.36)], stroke);
    p.add(Shape::line(
        vec![
            at(0.17, 0.51),
            at(0.23, 0.66),
            at(0.5, 0.82),
            at(0.77, 0.66),
            at(0.83, 0.51),
        ],
        stroke,
    ));
}

pub fn draw(
    mut contexts: EguiContexts,
    mut game: ResMut<Game>,
    mut thumbnails: Local<Thumbnails>,
    mut init: Local<bool>,
    mut exit: EventWriter<AppExit>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    if !*init {
        style(ctx);
        *init = true;
    }
    if !game.panel.open {
        if !game.hide_hud {
            hud::draw(ctx, &game);
        }
        return;
    }
    CentralPanel::default()
        .frame(Frame::NONE.fill(Color32::from_black_alpha(133)))
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            let size = (screen.size() - vec2(40., 40.)).min(vec2(1110., 690.));
            let rect = Rect::from_center_size(screen.center(), size);
            let p = ui.painter().clone();
            p.rect_filled(rect, 9, SHELL);
            p.rect_stroke(rect, 9, Stroke::new(1f32, BORDER), StrokeKind::Inside);
            let origin = rect.min + vec2(15., 11.);
            mark(&p, origin, 34.);
            mono(
                &p,
                origin + vec2(44., 9.),
                Align2::LEFT_CENTER,
                "DÁRSENA",
                15.,
                LIT,
            );
            mono(
                &p,
                origin + vec2(44., 26.),
                Align2::LEFT_CENTER,
                "09  /  TALLER",
                11.,
                GOLD,
            );
            let tabs = Rect::from_min_max(
                rect.min + vec2(162., 0.),
                rect.right_top() + vec2(-52., 57.),
            );
            let width = tabs.width() / Page::ALL.len() as f32;
            for (i, page) in Page::ALL.into_iter().enumerate() {
                let r =
                    Rect::from_min_size(tabs.min + vec2(i as f32 * width, 0.), vec2(width, 57.));
                let res = ui.interact(r, Id::new(("tab", i)), Sense::click());
                let selected = game.panel.page == page;
                if res.hovered() || selected {
                    p.rect_filled(r, 0, CARD);
                }
                if selected {
                    p.rect_filled(
                        Rect::from_min_size(r.left_bottom() - vec2(0., 3.), vec2(width, 3.)),
                        0,
                        GOLD,
                    );
                }
                label(
                    &p,
                    r.center(),
                    Align2::CENTER_CENTER,
                    page.name(),
                    if width > 95. { 16. } else { 13. },
                    if selected { GOLD } else { LIT },
                );
                if res.clicked() {
                    game.panel.page = page;
                    game.panel.binding = None;
                }
            }
            if ui
                .put(
                    Rect::from_center_size(rect.right_top() + vec2(-27., 28.), vec2(30., 30.)),
                    Button::new("×"),
                )
                .clicked()
            {
                game.close();
            }
            p.hline(rect.x_range(), rect.top() + 57., Stroke::new(1f32, BORDER));
            let body = Rect::from_min_max(rect.min + vec2(14., 71.), rect.max - vec2(14., 51.));
            region(ui, "cuerpo", body, |ui| match game.panel.page {
                Page::Catalog => catalog(ui, &mut game, &mut thumbnails),
                page => {
                    ScrollArea::vertical()
                        .id_salt(page.name())
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 10.).max(300.));
                            panels::page(ui, &mut game, page);
                        });
                }
            });
            p.hline(
                rect.x_range(),
                rect.bottom() - 39.,
                Stroke::new(1f32, BORDER),
            );
            let hint = if game.panel.held {
                format!(
                    "Suelta {} para volver",
                    game.settings.key_label(Action::Menu)
                )
            } else {
                "Esc / Tab   Volver".into()
            };
            mono(
                &p,
                rect.left_bottom() + vec2(16., -20.),
                Align2::LEFT_CENTER,
                hint,
                13.,
                SOFT,
            );
            if game.message_time > 0. {
                let area = Rect::from_min_max(
                    rect.left_bottom() + vec2(235., -38.),
                    rect.max - vec2(16., 0.),
                );
                let text = game
                    .notice
                    .chars()
                    .take((area.width() / 8.) as usize)
                    .collect::<String>();
                label(
                    &p,
                    area.right_center(),
                    Align2::RIGHT_CENTER,
                    text,
                    14.,
                    GOLD,
                );
            } else {
                mono(
                    &p,
                    rect.max - vec2(16., 20.),
                    Align2::RIGHT_CENTER,
                    format!(
                        "{}  /  {} piezas   ·   {} uniones",
                        game.sim.scene.map.name(),
                        game.sim.scene.parts.bodies.len(),
                        game.sim.scene.parts.links.len()
                    ),
                    13.,
                    AQUA,
                );
            }
        });
    if game.panel.exit {
        game.close();
        exit.send(AppExit::Success);
    }
}

fn catalog(ui: &mut Ui, g: &mut Game, thumbs: &mut Thumbnails) {
    let rect = ui.max_rect();
    let sidebar = if rect.width() > 890. { 174. } else { 137. };
    let side = Rect::from_min_size(rect.min, vec2(sidebar, rect.height()));
    let p = ui.painter().clone();
    p.rect_filled(side, 6, BLACK);
    region(ui, "grupos", side.shrink(9.), |ui| {
        ui.add_space(4.);
        ui.label(
            RichText::new("BIBLIOTECA")
                .monospace()
                .size(13.)
                .color(SOFT),
        );
        ui.add_space(4.);
        for (i, title) in CATEGORIES.iter().enumerate() {
            let (r, res) = ui.allocate_exact_size(
                vec2(
                    ui.available_width(),
                    if side.height() < 430. { 27. } else { 33. },
                ),
                Sense::click(),
            );
            let active = g.panel.category == i;
            if active || res.hovered() {
                p.rect_filled(r, 4, if active { GOLD } else { CARD });
            }
            let count = filtered(i, "", &g.settings.favorites, &g.settings.recent).len();
            label(
                &p,
                r.left_center() + vec2(8., 0.),
                Align2::LEFT_CENTER,
                title,
                14.,
                if active { BLACK } else { LIT },
            );
            mono(
                &p,
                r.right_center() - vec2(8., 0.),
                Align2::RIGHT_CENTER,
                count,
                12.,
                if active { BLACK } else { SOFT },
            );
            if res.clicked() {
                g.panel.category = i;
                g.panel.index = 0;
                g.panel.query.clear();
            }
        }
        ui.separator();
        ui.checkbox(&mut g.edit.fixed, "Colocar fijo");
        ui.checkbox(&mut g.edit.align, "Alinear a cara");
        if ui.available_height() >= 32. {
            let mut grid = g.edit.grid > 0.;
            if ui.checkbox(&mut grid, "Cuadrícula").changed() {
                g.edit.grid = if grid { 0.25 } else { 0. };
            }
        }
    });
    let content = Rect::from_min_max(rect.min + vec2(sidebar + 14., 0.), rect.max);
    let top = Rect::from_min_size(content.min, vec2(content.width(), 35.));
    let edit = TextEdit::singleline(&mut g.panel.query)
        .hint_text("Buscar piezas y mecanismos")
        .margin(Margin::symmetric(10, 7));
    let search = ui.put(
        Rect::from_min_size(top.min, vec2(top.width() * 0.59, 34.)),
        edit,
    );
    if search.changed() {
        g.panel.index = 0;
    }
    if g.panel.query.chars().count() > 80 {
        g.panel.query = g.panel.query.chars().take(80).collect();
    }
    if search.clicked() {
        g.panel.held = false;
    }
    let mut entries = filtered(
        g.panel.category,
        &g.panel.query,
        &g.settings.favorites,
        &g.settings.recent,
    );
    if g.edit.clipboard.is_some() && g.panel.query.is_empty() && g.panel.category == 5 {
        entries.push(Entry::Clipboard);
    }
    mono(
        &p,
        top.right_center() - vec2(5., 0.),
        Align2::RIGHT_CENTER,
        format!("{}   /   Flechas + Intro", entries.len()),
        13.,
        SOFT,
    );
    let items = Rect::from_min_max(
        top.left_bottom() + vec2(0., 11.),
        content.max - vec2(0., 58.),
    );
    let columns = ((items.width() + 9.) / 140.).floor().clamp(3., 6.) as usize;
    let w = (items.width() - 12. - (columns - 1) as f32 * 9.) / columns as f32;
    let h = if items.height() < 330. { 101. } else { 121. };
    let ctx = ui.ctx().clone();
    let mut choose = None;
    let mut hovered = None;
    let mut scroll = false;
    if !entries.is_empty() {
        let press = |key| ctx.input(|i| i.key_pressed(key));
        let mut index = g.panel.index as isize;
        for (key, shift) in [
            (Key::ArrowUp, -(columns as isize)),
            (Key::ArrowDown, columns as isize),
            (Key::ArrowLeft, -1),
            (Key::ArrowRight, 1),
        ] {
            if press(key) && (!search.has_focus() || shift.abs() > 1) {
                index += shift;
                scroll = true;
            }
        }
        g.panel.index = index.clamp(0, entries.len() as isize - 1) as usize;
        if press(Key::Enter) {
            choose = Some(entries[g.panel.index]);
        }
    }
    region(ui, "tarjetas", items, |ui| {
        if entries.is_empty() {
            let hint = if !g.panel.query.is_empty() {
                "Prueba otra búsqueda o cambia de categoría."
            } else if g.panel.category == 6 {
                "Usa la estrella de una pieza para guardarla aquí."
            } else {
                "Elige una pieza para verla en Recientes."
            };
            label(&p, items.center(), Align2::CENTER_CENTER, hint, 15., SOFT);
            return;
        }
        ScrollArea::vertical()
            .id_salt(("lista", g.panel.category))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let total = entries.len().div_ceil(columns);
                let (bounds, _) = ui.allocate_exact_size(
                    vec2(items.width() - 12., total as f32 * (h + 9.) - 9.),
                    Sense::hover(),
                );
                for (i, &entry) in entries.iter().enumerate() {
                    let pos = bounds.min
                        + vec2(
                            (i % columns) as f32 * (w + 9.),
                            (i / columns) as f32 * (h + 9.),
                        );
                    let r = Rect::from_min_size(pos, vec2(w, h));
                    if scroll && g.panel.index == i {
                        ui.scroll_to_rect(r, Some(Align::Center));
                    }
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let res = ui.interact(r, Id::new(("entry", entry)), Sense::click());
                    let p = ui.painter();
                    let star =
                        Rect::from_min_size(r.right_top() + vec2(-30., 1.), Vec2::splat(29.));
                    let hot = res.hovered();
                    let selected = i == g.panel.index;
                    let edge = if hot {
                        AQUA
                    } else if selected {
                        GOLD
                    } else {
                        BORDER
                    };
                    p.rect_filled(
                        r,
                        6,
                        if hot {
                            Color32::from_rgb(44, 70, 81)
                        } else {
                            CARD
                        },
                    );
                    p.rect_stroke(
                        r,
                        6,
                        Stroke::new(if hot || selected { 2f32 } else { 1f32 }, edge),
                        StrokeKind::Inside,
                    );
                    let mid = r.center() - vec2(0., 12.);
                    let art = Rect::from_center_size(mid, vec2((h - 34.) * 1.46, h - 34.));
                    if entry != Entry::Clipboard {
                        let tex = thumbs.get(&ctx, entry);
                        p.image(
                            tex.id(),
                            art,
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            Color32::WHITE,
                        );
                        let fav = g.settings.favorites.contains(&entry);
                        label(
                            p,
                            star.center(),
                            Align2::CENTER_CENTER,
                            if fav { "★" } else { "☆" },
                            19.,
                            if fav { GOLD } else { SOFT },
                        );
                    } else {
                        mono(p, mid, Align2::CENTER_CENTER, "[ + ]", 28., AQUA);
                    }
                    if matches!(entry, Entry::Prefab(_)) {
                        mono(p, r.min + vec2(9., 8.), Align2::LEFT_TOP, "KIT", 11., AQUA);
                    }
                    label(
                        p,
                        r.center_bottom() - vec2(0., 17.),
                        Align2::CENTER_CENTER,
                        entry.name(),
                        14.,
                        LIT,
                    );
                    if hot {
                        hovered = Some(entry);
                    }
                    if res.clicked() {
                        if res.interact_pointer_pos().is_some_and(|p| star.contains(p))
                            && entry != Entry::Clipboard
                        {
                            let fav = &mut g.settings.favorites;
                            if fav.contains(&entry) {
                                fav.retain(|&e| e != entry);
                            } else {
                                fav.push(entry);
                            }
                        } else {
                            choose = Some(entry);
                        }
                    }
                }
            });
    });
    let info = Rect::from_min_max(items.left_bottom() + vec2(0., 8.), content.max);
    if let Some(item) = hovered.or_else(|| entries.get(g.panel.index).copied()) {
        let name = match item {
            Entry::Part(kind) => format!(
                "{}   /   {:.1} kg   /   {}",
                item.name(),
                kind.spec().mass,
                kind.spec().material.properties().label
            ),
            Entry::Prefab(kit) => format!(
                "{}   /   {} piezas",
                item.name(),
                kit.assemble().bodies.len()
            ),
            Entry::Clipboard => "Portapapeles".to_string(),
        };
        region(ui, "ficha", info, |ui| {
            ui.spacing_mut().item_spacing.y = 1.;
            ui.label(RichText::new(name).color(GOLD).size(15.).strong());
            ui.label(RichText::new(item.hint()).color(SOFT).size(13.));
        });
    }
    if let Some(entry) = choose {
        search.surrender_focus();
        g.choose(entry);
    }
}
