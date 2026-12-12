//! Две цветовые схемы — Catppuccin Latte (светлая) и Catppuccin Frappé
//! (тёмная), — и слежение за системной темой.
//!
//! Палитры Catppuccin: <https://catppuccin.com> (свободная палитра,
//! здесь приведены только значения цветов).
//!
//! Системная тема читается через xdg-desktop-portal: Wayland не присылает
//! окну событие смены темы (winit его не эмулирует), поэтому egui сам
//! ничего не узнаёт — приложение запрашивает тему у рабочего стола и
//! слушает её изменения.

use std::sync::mpsc::Sender;

use eframe::egui::{Color32, Context, Theme};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

/// Цвета интерфейса. Все поля — `Color32`, поэтому палитру можно копировать
/// и передавать в замыкания без заимствований.
#[derive(Clone, Copy)]
pub struct Palette {
    /// Фон центральной области.
    pub bg: Color32,
    /// Фон панели со списком папок.
    pub panel: Color32,
    /// Фон строки списка (чередуются row/row_alt).
    pub row: Color32,
    pub row_alt: Color32,
    /// Подсветка строки под курсором.
    pub row_hover: Color32,
    /// Основной текст.
    pub text: Color32,
    /// Вторичный текст, неактивные пиктограммы.
    pub muted: Color32,
    /// Акцент: открытый список, активная сортировка, теги.
    pub accent: Color32,
    /// Границы и разделители.
    pub border: Color32,
    /// Ошибки сохранения.
    pub danger: Color32,
}

impl Palette {
    /// `dark == true` → Catppuccin Frappé, иначе Catppuccin Latte.
    pub fn from_dark(dark: bool) -> Self {
        if dark {
            // Frappé: crust, mantle, base, surface0, subtext0, text, blue, red.
            Self {
                bg: Color32::from_rgb(0x29, 0x2c, 0x3c),        // mantle
                panel: Color32::from_rgb(0x23, 0x26, 0x34),     // crust
                row: Color32::from_rgb(0x30, 0x34, 0x46),       // base
                row_alt: Color32::from_rgb(0x29, 0x2c, 0x3c),   // mantle
                row_hover: Color32::from_rgb(0x41, 0x45, 0x59), // surface0
                text: Color32::from_rgb(0xc6, 0xd0, 0xf5),      // text
                muted: Color32::from_rgb(0xa5, 0xad, 0xce),     // subtext0
                accent: Color32::from_rgb(0x8c, 0xaa, 0xee),    // blue
                border: Color32::from_rgb(0x41, 0x45, 0x59),    // surface0
                danger: Color32::from_rgb(0xe7, 0x82, 0x84),    // red
            }
        } else {
            // Latte: crust, mantle, base, surface0, subtext0, text, blue, red.
            Self {
                bg: Color32::from_rgb(0xe6, 0xe9, 0xef),        // mantle
                panel: Color32::from_rgb(0xdc, 0xe0, 0xe8),     // crust
                row: Color32::from_rgb(0xef, 0xf1, 0xf5),       // base
                row_alt: Color32::from_rgb(0xe6, 0xe9, 0xef),   // mantle
                row_hover: Color32::from_rgb(0xbc, 0xc0, 0xcc), // surface0
                text: Color32::from_rgb(0x4c, 0x4f, 0x69),      // text
                muted: Color32::from_rgb(0x6c, 0x6f, 0x85),     // subtext0
                accent: Color32::from_rgb(0x1e, 0x66, 0xf5),    // blue
                border: Color32::from_rgb(0xbc, 0xc0, 0xcc),    // surface0
                danger: Color32::from_rgb(0xd2, 0x0f, 0x39),    // red
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Системная тема через xdg-desktop-portal (org.freedesktop.portal.Settings).
// ---------------------------------------------------------------------------

const PORTAL_DEST: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_IFACE: &str = "org.freedesktop.portal.Settings";
/// Пространства имён с ключом `color-scheme`: GNOME и стандарт freedesktop.
const NAMESPACES: [&str; 2] = ["org.gnome.desktop.interface", "org.freedesktop.appearance"];

/// Текущая системная тема; `None` — портал недоступен (тогда остаётся
/// выбор egui по умолчанию).
pub fn read_system_theme() -> Option<Theme> {
    let conn = Connection::session().ok()?;
    let proxy = Proxy::new(&conn, PORTAL_DEST, PORTAL_PATH, PORTAL_IFACE).ok()?;
    read_from(&proxy)
}

fn read_from(proxy: &Proxy) -> Option<Theme> {
    for ns in NAMESPACES {
        let Ok((value,)) = proxy.call::<_, _, (OwnedValue,)>("Read", &(ns, "color-scheme")) else {
            continue;
        };
        if let Some(theme) = theme_of(&value) {
            return Some(theme);
        }
    }
    None
}

/// Следит за системной темой в фоновом потоке: сначала читает её, дальше
/// слушает сигнал `SettingChanged` и шлёт изменения в канал; UI применяет
/// их в следующем кадре. Отправка не удалась — приложение закрыто, поток
/// завершается.
pub fn watch_system_theme(tx: Sender<Theme>, ctx: Context) {
    let Ok(conn) = Connection::session() else {
        return;
    };
    let Ok(proxy) = Proxy::new(&conn, PORTAL_DEST, PORTAL_PATH, PORTAL_IFACE) else {
        return;
    };
    // Подписка до первого чтения: изменение между чтением и подписью не потеряется.
    let Ok(signals) = proxy.receive_signal("SettingChanged") else {
        return;
    };

    let mut last = read_from(&proxy);
    if let Some(theme) = last {
        if tx.send(theme).is_err() {
            return;
        }
        ctx.request_repaint();
    }

    for msg in signals {
        let body = msg.body();
        let Ok((ns, key, value)) = body.deserialize::<(String, String, OwnedValue)>() else {
            continue;
        };
        if !NAMESPACES.contains(&ns.as_str()) || key != "color-scheme" {
            continue;
        }
        let Some(theme) = theme_of(&value) else {
            continue;
        };
        if Some(theme) == last {
            continue; // одно изменение приходит сигналом на каждое пространство имён
        }
        last = Some(theme);
        if tx.send(theme).is_err() {
            return; // приложение закрыто
        }
        ctx.request_repaint();
    }
}

/// Разбор значения `color-scheme`: строка у GNOME (`prefer-dark` и т.п.),
/// целое у freedesktop (0 — нет предпочтения, 1 — тёмная, 2 — светлая).
///
/// Портал отдаёт значение как вариант (`v`) — раскрываем обёртки.
fn theme_of(value: &Value) -> Option<Theme> {
    let mut value = value;
    while let Value::Value(inner) = value {
        value = inner;
    }
    match value {
        Value::Str(s) => match s.as_str() {
            "prefer-dark" => Some(Theme::Dark),
            // «Без предпочтения» — светлый: так выглядит система по умолчанию.
            "default" => Some(Theme::Light),
            "prefer-light" => Some(Theme::Light),
            _ => None,
        },
        Value::U32(1) => Some(Theme::Dark),
        Value::U32(2) | Value::U32(0) => Some(Theme::Light),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn разбор_значений_color_scheme() {
        assert_eq!(
            theme_of(&Value::Str("prefer-dark".into())),
            Some(Theme::Dark)
        );
        assert_eq!(
            theme_of(&Value::Str("prefer-light".into())),
            Some(Theme::Light)
        );
        // «Без предпочтения» — светлая тема.
        assert_eq!(theme_of(&Value::Str("default".into())), Some(Theme::Light));
        assert_eq!(theme_of(&Value::Str("что-то иное".into())), None);
        // Значение приходит в варианте (v) — обёртка должна раскрываться.
        let nested = Value::Value(Box::new(Value::Str("prefer-dark".into())));
        assert_eq!(theme_of(&nested), Some(Theme::Dark));
        // freedesktop: 0 — нет предпочтения, 1 — тёмная, 2 — светлая.
        assert_eq!(theme_of(&Value::U32(1)), Some(Theme::Dark));
        assert_eq!(theme_of(&Value::U32(2)), Some(Theme::Light));
        assert_eq!(theme_of(&Value::U32(0)), Some(Theme::Light));
        assert_eq!(theme_of(&Value::Bool(true)), None);
    }
}
