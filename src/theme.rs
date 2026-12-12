//! Две цветовые схемы — светлая и тёмная.
//!
//! Схема выбирается по системной теме окна (egui следует за темой рабочего
//! стола), палитра применяется к панелям, строкам и пиктограммам.

use eframe::egui::Color32;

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
    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_rgb(0x1b, 0x1b, 0x1d),
                panel: Color32::from_rgb(0x23, 0x23, 0x26),
                row: Color32::from_rgb(0x26, 0x26, 0x2a),
                row_alt: Color32::from_rgb(0x2b, 0x2b, 0x30),
                row_hover: Color32::from_rgb(0x33, 0x33, 0x3a),
                text: Color32::from_rgb(0xe9, 0xe9, 0xe7),
                muted: Color32::from_rgb(0x9a, 0x9a, 0x94),
                accent: Color32::from_rgb(0x7f, 0xa8, 0xe0),
                border: Color32::from_rgb(0x38, 0x38, 0x3d),
                danger: Color32::from_rgb(0xe0, 0x7f, 0x7f),
            }
        } else {
            Self {
                bg: Color32::from_rgb(0xf7, 0xf7, 0xf5),
                panel: Color32::from_rgb(0xed, 0xed, 0xea),
                row: Color32::from_rgb(0xff, 0xff, 0xff),
                row_alt: Color32::from_rgb(0xf4, 0xf4, 0xf1),
                row_hover: Color32::from_rgb(0xe9, 0xe9, 0xe5),
                text: Color32::from_rgb(0x1b, 0x1b, 0x1a),
                muted: Color32::from_rgb(0x77, 0x77, 0x6f),
                accent: Color32::from_rgb(0x2e, 0x6f, 0xb7),
                border: Color32::from_rgb(0xdc, 0xdc, 0xd7),
                danger: Color32::from_rgb(0xb2, 0x3b, 0x3b),
            }
        }
    }
}
