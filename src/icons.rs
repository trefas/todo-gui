//! Плоские монохромные пиктограммы.
//!
//! Эмодзи не используются: они разноцветные и по-разному выглядят в разных
//! шрифтах. Все значки рисуются векторно одним цветом палитры, поэтому
//! одинаково читаются в светлой и тёмной схеме.

use eframe::egui::epaint::Shape;
use eframe::egui::{
    pos2, vec2, Align2, Color32, FontId, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    Vec2,
};

use crate::theme::Palette;

/// Толщина линий всех пиктограмм — общий стиль.
const LINE: f32 = 1.7;

/// Кнопка-пиктограмма: квадратная ячейка, значок по центру, подсветка
/// при наведении и подсказка — общие для всех значков.
pub fn button(
    ui: &mut Ui,
    size: Vec2,
    pal: Palette,
    draw: impl FnOnce(&Painter, Rect, Color32),
    tip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        if hovered {
            ui.painter().rect_filled(rect, 4.0, pal.row_hover);
        }
        let color = if hovered { pal.text } else { pal.muted };
        let inner = rect.shrink(4.0);
        draw(ui.painter(), inner, color);
    }
    resp.on_hover_text(tip)
}

fn stroke(color: Color32) -> Stroke {
    Stroke::new(LINE, color)
}

/// «+» — создание списка или добавление задачи.
pub fn plus(p: &Painter, r: Rect, c: Color32) {
    let s = stroke(c);
    let (cx, cy) = (r.center().x, r.center().y);
    let d = r.width().min(r.height()) * 0.32;
    p.line_segment([pos2(cx - d, cy), pos2(cx + d, cy)], s);
    p.line_segment([pos2(cx, cy - d), pos2(cx, cy + d)], s);
}

/// Галочка — применить правку.
pub fn check(p: &Painter, r: Rect, c: Color32) {
    let s = stroke(c);
    let (w, h) = (r.width(), r.height());
    p.line_segment(
        [
            pos2(r.left() + w * 0.20, r.top() + h * 0.55),
            pos2(r.left() + w * 0.42, r.top() + h * 0.76),
        ],
        s,
    );
    p.line_segment(
        [
            pos2(r.left() + w * 0.42, r.top() + h * 0.76),
            pos2(r.left() + w * 0.82, r.top() + h * 0.24),
        ],
        s,
    );
}

/// Крестик — отменить правку.
pub fn cross(p: &Painter, r: Rect, c: Color32) {
    let s = stroke(c);
    let (w, h) = (r.width(), r.height());
    p.line_segment(
        [
            pos2(r.left() + w * 0.26, r.top() + h * 0.26),
            pos2(r.right() - w * 0.26, r.bottom() - h * 0.26),
        ],
        s,
    );
    p.line_segment(
        [
            pos2(r.right() - w * 0.26, r.top() + h * 0.26),
            pos2(r.left() + w * 0.26, r.bottom() - h * 0.26),
        ],
        s,
    );
}

/// Корзина — удалить строку.
pub fn trash(p: &Painter, r: Rect, c: Color32) {
    let s = stroke(c);
    let (l, t, w, h) = (r.left(), r.top(), r.width(), r.height());
    // Ручка
    p.line_segment(
        [
            pos2(l + w * 0.38, t + h * 0.10),
            pos2(l + w * 0.62, t + h * 0.10),
        ],
        s,
    );
    // Крышка
    p.line_segment(
        [
            pos2(l + w * 0.20, t + h * 0.26),
            pos2(l + w * 0.80, t + h * 0.26),
        ],
        s,
    );
    // Корпус
    let body = Rect::from_min_max(
        pos2(l + w * 0.26, t + h * 0.36),
        pos2(l + w * 0.74, r.bottom() - h * 0.06),
    );
    p.rect_stroke(body, 2.0, s, StrokeKind::Inside);
    // Внутренние полоски
    let x = body.center().x;
    for dx in [-w * 0.11, w * 0.11] {
        p.line_segment(
            [
                pos2(x + dx, body.top() + h * 0.14),
                pos2(x + dx, body.bottom() - h * 0.12),
            ],
            s,
        );
    }
}

/// Карандаш — редактировать поля строки.
pub fn pencil(p: &Painter, r: Rect, c: Color32) {
    let s = stroke(c);
    let (w, h) = (r.width(), r.height());
    let a = pos2(r.left() + w * 0.18, r.bottom() - h * 0.18); // остриё
    let b = pos2(r.right() - w * 0.22, r.top() + h * 0.22); // ластик
    p.line_segment([a, b], s);

    let dir = (b - a).normalized();
    let perp = vec2(-dir.y, dir.x);
    let half = w * 0.10;
    // Остриё — небольшой треугольник вдоль корпуса.
    let tip = a - dir * (w * 0.14);
    p.add(Shape::convex_polygon(
        vec![tip, a + perp * half, a - perp * half],
        c,
        Stroke::NONE,
    ));
    // Поперечная риска у основания (граница заточки).
    p.line_segment([b + perp * half, b - perp * half], s);
}

/// Дискета — сохранить список.
pub fn floppy(p: &Painter, r: Rect, c: Color32) {
    let s = stroke(c);
    let outer = r.expand(-1.0);
    p.rect_stroke(outer, 3.0, s, StrokeKind::Inside);
    let (l, t, w, h) = (outer.left(), outer.top(), outer.width(), outer.height());
    // Метка сверху
    let label = Rect::from_min_max(
        pos2(l + w * 0.20, t + h * 0.14),
        pos2(l + w * 0.80, t + h * 0.46),
    );
    p.rect_stroke(label, 1.0, s, StrokeKind::Inside);
    // Окошко шторки снизу
    let shutter = Rect::from_min_max(
        pos2(l + w * 0.30, t + h * 0.60),
        pos2(l + w * 0.70, t + h * 0.88),
    );
    p.rect_stroke(shutter, 1.0, s, StrokeKind::Inside);
}

/// Цифра в рамке — приоритет: 0️⃣…3️⃣, циклически.
pub fn digit(p: &Painter, r: Rect, n: u32, c: Color32) {
    let box_rect = Rect::from_center_size(r.center(), Vec2::new(26.0, r.height().min(22.0)));
    p.rect_stroke(box_rect, 4.0, stroke(c), StrokeKind::Inside);
    p.text(
        box_rect.center(),
        Align2::CENTER_CENTER,
        n.to_string(),
        FontId::proportional((box_rect.height() * 0.66).clamp(11.0, 14.0)),
        c,
    );
}

/// Треугольник направления сортировки у активного заголовка поля.
pub fn sort_arrow(p: &Painter, r: Rect, up: bool, c: Color32) {
    let c0 = r.center();
    let (half_w, half_h) = (r.width() * 0.42, r.height() * 0.34);
    let (top, bottom) = if up {
        (-half_h, half_h)
    } else {
        (half_h, -half_h)
    };
    let points = vec![
        pos2(c0.x, c0.y + top),
        pos2(c0.x + half_w, c0.y + bottom),
        pos2(c0.x - half_w, c0.y + bottom),
    ];
    p.add(Shape::convex_polygon(points, c, Stroke::NONE));
}
