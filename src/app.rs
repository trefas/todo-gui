//! Окно приложения: слева — дерево папок со списками `.todo`, справа —
//! сам список задач.
//!
//! Каждое изменение модели сразу пишется на диск (см. [`store::save`]):
//! аварийный выход не теряет данных. 💾 в шапке — принудительное сохранение
//! для спокойствия, Ctrl+S — то же самое с клавиатуры.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, pos2, Align, Align2, Color32, FontId, Label, Layout, Rect, RichText, Sense, Stroke,
    TextEdit, Ui, UiBuilder, Vec2,
};

use crate::icons;
use crate::model::{self, Column, Line, Sort, Task, FILE_NAME};
use crate::store::{self, Node};
use crate::theme::Palette;

// Единая сетка колонок: шапка, строки и правка обязаны совпадать по ширине,
// иначе заголовки «уедут» относительно данных.
const ROW_H: f32 = 30.0;
const HEADER_H: f32 = 26.0;
const TOPBAR_H: f32 = 30.0;
const BOTTOMBAR_H: f32 = 36.0;
const EDIT_H: f32 = 44.0;
const W_STATUS: f32 = 60.0;
const W_PRIO: f32 = 80.0;
const W_PROJECT: f32 = 124.0;
const W_CONTEXT: f32 = 124.0;
/// Две кнопки строки: редактировать и удалить.
const W_ACTIONS: f32 = 74.0;
const CELL_GAP: f32 = 6.0;
/// Сколько промежутков между ячейками строки (6 ячеек — 5 промежутков).
const GAPS: f32 = 5.0 * CELL_GAP;
/// Сколько секунд держится подтверждение «Сохранено».
const FLASH_SECS: f32 = 3.0;

/// Ширина колонки «Текст»: всё остальное зафиксировано сеткой.
fn text_width(avail: f32) -> f32 {
    let fixed = W_STATUS + W_PRIO + W_PROJECT + W_CONTEXT + W_ACTIONS + GAPS;
    (avail - fixed).max(120.0)
}

/// Открытая правка одной строки.
struct EditState {
    /// Индекс строки в файле.
    idx: usize,
    text: String,
    project: String,
    context: String,
    /// Поставить фокус в поле текста при следующем кадре.
    focus: bool,
    /// Правка открыта для только что добавленной строки: отмена её удаляет.
    is_new: bool,
}

/// Действия, накопленные за кадр, применяются после отрисовки: так не
/// возникает конфликтов заимствований между чтением модели и правкой.
enum Action {
    Save,
    Sort(Column),
    Toggle(usize),
    Priority(usize),
    Edit(usize),
    Delete(usize),
    Add,
    Commit,
    Cancel,
}

pub struct TodoApp {
    ctx: egui::Context,
    pal: Palette,
    home: PathBuf,
    /// Глобальный список CLI (`$XDG_DATA_HOME/todo/.todo`).
    global: PathBuf,
    tree: Option<Node>,
    /// Открытый файл `.todo`; `None` — список ещё не выбран.
    open: Option<PathBuf>,
    lines: Vec<Line>,
    sort: Option<Sort>,
    edit: Option<EditState>,
    /// Последняя ошибка записи: видна, пока не пройдёт успешное сохранение.
    error: Option<String>,
    /// Короткое подтверждение («Сохранено», «Создан …»).
    flash: Option<(String, Instant)>,
    /// Тема из системных настроек, доставленная фоновым потоком.
    theme_rx: Receiver<egui::Theme>,
}

impl TodoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        // Без внутренних полей у ScrollArea строки списка совпадают по
        // ширине с заголовками колонок.
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |s| {
                s.spacing.scroll.content_margin = egui::Margin::same(0);
            });
        }
        let dark = match crate::theme::read_system_theme() {
            Some(theme) => {
                ctx.set_theme(theme);
                theme == egui::Theme::Dark
            }
            // Портал недоступен — оставляем выбор egui.
            None => ctx.theme() == egui::Theme::Dark,
        };
        // Фоновый поток слушает смену системной темы и присылает её сюда.
        let (theme_tx, theme_rx) = mpsc::channel();
        let watcher_ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("system-theme".into())
            .spawn(move || crate::theme::watch_system_theme(theme_tx, watcher_ctx));
        let home = store::home();
        let global = store::global_list_path();
        let tree = store::scan_home(&home);
        Self {
            ctx,
            pal: Palette::from_dark(dark),
            home,
            global,
            tree,
            open: None,
            lines: Vec::new(),
            sort: None,
            edit: None,
            error: None,
            flash: None,
            theme_rx,
        }
    }

    // -----------------------------------------------------------------
    // Левая панель: папки, в которых найден файл .todo
    // -----------------------------------------------------------------

    fn left_panel(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        ui.painter().rect_filled(ui.max_rect(), 0.0, pal.panel);
        ui.spacing_mut().item_spacing = Vec2::new(CELL_GAP, CELL_GAP);

        let mut create = false;
        ui.horizontal(|ui| {
            let r = icons::button(
                ui,
                Vec2::splat(28.0),
                pal,
                icons::plus,
                "Создать список .todo в выбранной папке",
            );
            if r.clicked() {
                create = true;
            }
            ui.add(
                Label::new(
                    RichText::new("Папки со списками")
                        .strong()
                        .size(13.5)
                        .color(pal.text),
                )
                .truncate(),
            );
        });
        if create {
            self.create_list();
        }
        ui.separator();

        // Глобальный список CLI — выше дерева, он не в домашнем обходе.
        let gsel = self.open.as_deref() == Some(self.global.as_path());
        let gtext = RichText::new("Глобальный список")
            .size(13.5)
            .color(if gsel { pal.accent } else { pal.text });
        let g = ui
            .selectable_label(gsel, gtext)
            .on_hover_text(self.global.display().to_string());
        if g.clicked() {
            let path = self.global.clone();
            // Глобального списка может ещё не быть — открываемый список
            // создаётся пустым, как это делает CLI при первом добавлении.
            if !path.exists() {
                if let Err(e) = store::save(&path, &[]) {
                    self.error =
                        Some(format!("Не удалось создать {}: {e}", path.display()));
                }
            }
            if path.exists() {
                self.open_list(path);
            }
        }
        ui.separator();

        let tree = self.tree.as_ref();
        if let Some(tree) = tree {
            let open = self.open.clone();
            let mut clicked: Option<PathBuf> = None;
            egui::ScrollArea::vertical()
                .id_salt("tree")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(p) = node_ui(ui, tree, open.as_deref(), 0, pal) {
                        clicked = Some(p);
                    }
                });
            if let Some(path) = clicked {
                self.open_list(path);
            }
        } else {
            ui.add_space(8.0);
            ui.label(
                RichText::new("В домашнем каталоге нет файлов .todo")
                    .color(pal.muted),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Создайте первый список кнопкой «+».")
                    .size(12.0)
                    .color(pal.muted),
            );
        }
    }

    // -----------------------------------------------------------------
    // Правая часть: сам список
    // -----------------------------------------------------------------

    fn right_panel(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        ui.painter().rect_filled(ui.max_rect(), 0.0, pal.bg);
        ui.spacing_mut().item_spacing = Vec2::new(CELL_GAP, 6.0);

        let Some(path) = self.open.clone() else {
            ui.add_space(28.0);
            ui.label(
                RichText::new("Список не выбран")
                    .strong()
                    .size(16.0)
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Выберите папку слева или создайте новый список кнопкой «+».")
                    .color(pal.muted),
            );
            return;
        };

        let avail_w = ui.available_width();
        let avail_h = ui.available_height();

        // Клавиатура: Esc — отмена правки, Enter — применить, Ctrl+S — сохранить.
        let mut actions = Vec::new();
        if self.edit.is_some() {
            ui.ctx().input(|i| {
                if i.key_pressed(egui::Key::Escape) {
                    actions.push(Action::Cancel);
                }
                if i.key_pressed(egui::Key::Enter) {
                    actions.push(Action::Commit);
                }
            });
        }
        if ui
            .ctx()
            .input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S))
        {
            actions.push(Action::Save);
        }

        // Шапка: имя списка, статус сохранения, 💾.
        let title = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let status: Option<(String, Color32)> = self
            .error
            .clone()
            .map(|e| (e, pal.danger))
            .or_else(|| self.flash.as_ref().map(|(m, _)| (m.clone(), pal.accent)));
        ui.allocate_ui_with_layout(
            Vec2::new(avail_w, TOPBAR_H),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let r = icons::button(
                    ui,
                    Vec2::splat(26.0),
                    pal,
                    icons::floppy,
                    "Сохранить список сейчас (Ctrl+S)",
                );
                if r.clicked() {
                    actions.push(Action::Save);
                }
                if let Some((msg, color)) = status {
                    ui.label(RichText::new(msg).size(12.0).color(color));
                }
                ui.add(
                    Label::new(
                        RichText::new(title)
                            .size(13.0)
                            .color(pal.muted),
                    )
                    .truncate(),
                );
            },
        );

        // Заголовки колонок: клик меняет сортировку.
        let text_w = text_width(avail_w);
        ui.allocate_ui_with_layout(
            Vec2::new(avail_w, HEADER_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = CELL_GAP;
                for col in Column::ALL {
                    let w = match col {
                        Column::Status => W_STATUS,
                        Column::Priority => W_PRIO,
                        Column::Text => text_w,
                        Column::Project => W_PROJECT,
                        Column::Context => W_CONTEXT,
                    };
                    if header_cell(ui, w, col, self.sort, pal) {
                        actions.push(Action::Sort(col));
                    }
                }
                // Место под кнопки строк — иначе «Контекст» не совпадёт.
                ui.allocate_exact_size(Vec2::new(W_ACTIONS, HEADER_H), Sense::hover());
            },
        );

        // Строки списка.
        let order = model::sorted_task_indices(&self.lines, self.sort);
        let scroll_h =
            (avail_h - TOPBAR_H - HEADER_H - BOTTOMBAR_H - 4.0 * 6.0).max(80.0);
        egui::ScrollArea::vertical()
            .id_salt("rows")
            .auto_shrink([false, false])
            .max_height(scroll_h)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(CELL_GAP, 0.0);
                if order.is_empty() {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Список пуст — добавьте задачу кнопкой «+» внизу.")
                            .color(pal.muted),
                    );
                }
                for (n, &idx) in order.iter().enumerate() {
                    self.row_ui(ui, idx, n % 2 == 1, text_w, &mut actions);
                    if self.edit.as_ref().is_some_and(|e| e.idx == idx) {
                        self.edit_row_ui(ui, text_w, &mut actions);
                    }
                }
            });

        // Под списком: добавление задачи.
        ui.allocate_ui_with_layout(
            Vec2::new(avail_w, BOTTOMBAR_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let r = icons::button(
                    ui,
                    Vec2::new(34.0, 26.0),
                    pal,
                    icons::plus,
                    "Добавить задачу в конец списка",
                );
                if r.clicked() {
                    actions.push(Action::Add);
                }
                ui.label(
                    RichText::new("Добавить задачу")
                        .size(12.5)
                        .color(pal.muted),
                );
            },
        );

        for action in actions {
            self.apply(action);
        }
    }

    /// Одна строка списка: чекбокс, приоритет, текст, теги, кнопки.
    fn row_ui(
        &mut self,
        ui: &mut Ui,
        idx: usize,
        alt: bool,
        text_w: f32,
        actions: &mut Vec<Action>,
    ) {
        let pal = self.pal;
        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, ROW_H), Sense::hover());
        if ui.is_rect_visible(rect) {
            let bg = if resp.hovered() {
                pal.row_hover
            } else if alt {
                pal.row_alt
            } else {
                pal.row
            };
            ui.painter().rect_filled(rect, 0.0, bg);
            ui.painter().line_segment(
                [rect.left_bottom(), rect.right_bottom()],
                Stroke::new(1.0, pal.border),
            );
        }

        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().item_spacing.x = CELL_GAP;

        let Some(Line::Task(t)) = self.lines.get(idx) else {
            return;
        };

        let mut done = t.done;
        let r = child.add_sized(
            [W_STATUS, ROW_H],
            egui::Checkbox::without_text(&mut done),
        );
        if r.changed() {
            actions.push(Action::Toggle(idx));
        }

        let prio = t.prio.min(3);
        let r = icons::button(
            &mut child,
            Vec2::new(W_PRIO, ROW_H),
            pal,
            |p, r, c| icons::digit(p, r, prio, c),
            "Приоритет: клик меняет 0 → 1 → 2 → 3 → 0",
        );
        if r.clicked() {
            actions.push(Action::Priority(idx));
        }

        let mut rich = RichText::new(t.text.as_str()).size(13.5);
        rich = if t.done {
            rich.color(pal.muted).strikethrough()
        } else {
            rich.color(pal.text)
        };
        let r = child.add_sized([text_w, ROW_H], Label::new(rich).truncate());
        if let Some(d) = &t.date {
            r.on_hover_text(format!("Создано: {d}"));
        }

        let project = model::tag_value(&t.text, b'+').unwrap_or_default();
        child.add_sized(
            [W_PROJECT, ROW_H],
            Label::new(
                RichText::new(project)
                    .size(12.5)
                    .color(pal.accent),
            )
            .truncate(),
        );
        let context = model::tag_value(&t.text, b'@').unwrap_or_default();
        child.add_sized(
            [W_CONTEXT, ROW_H],
            Label::new(
                RichText::new(context)
                    .size(12.5)
                    .color(pal.accent),
            )
            .truncate(),
        );

        let r = icons::button(
            &mut child,
            Vec2::new(34.0, ROW_H),
            pal,
            icons::pencil,
            "Редактировать текст, проект и контекст",
        );
        if r.clicked() {
            actions.push(Action::Edit(idx));
        }
        let r = icons::button(
            &mut child,
            Vec2::new(34.0, ROW_H),
            pal,
            icons::trash,
            "Удалить строку",
        );
        if r.clicked() {
            actions.push(Action::Delete(idx));
        }
    }

    /// Правка под строкой: текст, проект, контекст и кнопки ✓/✗.
    fn edit_row_ui(&mut self, ui: &mut Ui, text_w: f32, actions: &mut Vec<Action>) {
        let pal = self.pal;
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, EDIT_H), Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter().rect_filled(rect, 0.0, pal.row_hover);
            ui.painter().line_segment(
                [rect.left_bottom(), rect.right_bottom()],
                Stroke::new(1.0, pal.border),
            );
        }

        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().item_spacing.x = CELL_GAP;
        child.allocate_exact_size(Vec2::new(W_STATUS, EDIT_H), Sense::hover());
        child.allocate_exact_size(Vec2::new(W_PRIO, EDIT_H), Sense::hover());

        let Some(e) = self.edit.as_mut() else {
            return;
        };
        let r = child.add_sized(
            [text_w, 34.0],
            TextEdit::singleline(&mut e.text)
                .desired_width(text_w - 12.0)
                .hint_text("текст задачи"),
        );
        if e.focus {
            r.request_focus();
            e.focus = false;
        }
        child.add_sized(
            [W_PROJECT, 34.0],
            TextEdit::singleline(&mut e.project).hint_text("+ проект"),
        );
        child.add_sized(
            [W_CONTEXT, 34.0],
            TextEdit::singleline(&mut e.context).hint_text("@ контекст"),
        );

        let r = icons::button(
            &mut child,
            Vec2::new(34.0, EDIT_H),
            pal,
            icons::check,
            "Применить (Enter)",
        );
        if r.clicked() {
            actions.push(Action::Commit);
        }
        let r = icons::button(
            &mut child,
            Vec2::new(34.0, EDIT_H),
            pal,
            icons::cross,
            "Отменить (Esc)",
        );
        if r.clicked() {
            actions.push(Action::Cancel);
        }
    }

    // -----------------------------------------------------------------
    // Операции над списком
    // -----------------------------------------------------------------

    /// Открытие списка: текущий сохраняется, новый читается с диска.
    /// Не переключается, если прошлый список сохранить не удалось.
    fn open_list(&mut self, path: PathBuf) {
        if self.open.as_ref() == Some(&path) {
            return;
        }
        if !self.save_now() {
            return;
        }
        match store::load(&path) {
            Ok(lines) => {
                self.lines = lines;
                self.edit = None;
                self.open = Some(path.clone());
                let name = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
                    "{name} — todo-gui"
                )));
                self.flash = Some((format!("Открыто: {name}"), Instant::now()));
            }
            Err(e) => {
                self.error = Some(format!("Не удалось открыть {}: {e}", path.display()))
            }
        }
    }

    /// Запись на диск. Ошибка остаётся на виду до следующего успешного
    /// сохранения — молчаливая потеря данных недопустима.
    /// `false` — сохранить не удалось.
    fn save_now(&mut self) -> bool {
        let Some(path) = self.open.clone() else {
            return true;
        };
        match store::save(&path, &self.lines) {
            Ok(()) => {
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("Не удалось сохранить {}: {e}", path.display()));
                false
            }
        }
    }

    /// Выбор папки системным средством и создание в ней пустого `.todo`.
    fn create_list(&mut self) {
        let start = self
            .open
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.home.clone());
        let Some(dir) = rfd::FileDialog::new()
            .set_title("Папка для нового списка .todo")
            .set_directory(start)
            .pick_folder()
        else {
            return;
        };

        let path = dir.join(FILE_NAME);
        if path.exists() {
            self.open_list(path);
            return;
        }
        match store::create(&path) {
            Ok(()) => {
                self.tree = store::scan_home(&self.home);
                self.open_list(path.clone());
                self.flash = Some((format!("Создан {}", path.display()), Instant::now()));
            }
            Err(e) => {
                self.error = Some(format!("Не удалось создать {}: {e}", path.display()))
            }
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Save => {
                if self.save_now() {
                    self.flash = Some(("Сохранено".to_string(), Instant::now()));
                }
            }
            Action::Sort(col) => {
                self.sort = match self.sort {
                    Some(s) if s.col == col => Some(Sort { col, asc: !s.asc }),
                    _ => Some(Sort {
                        col,
                        asc: col.default_asc(),
                    }),
                };
            }
            Action::Toggle(idx) => {
                if let Some(Line::Task(t)) = self.lines.get_mut(idx) {
                    t.done = !t.done;
                }
                self.save_now();
            }
            Action::Priority(idx) => {
                if let Some(Line::Task(t)) = self.lines.get_mut(idx) {
                    t.prio = (t.prio.min(3) + 1) % 4;
                }
                self.save_now();
            }
            Action::Edit(idx) => {
                if let Some(Line::Task(t)) = self.lines.get(idx) {
                    self.edit = Some(EditState {
                        idx,
                        text: t.text.clone(),
                        project: model::tag_value(&t.text, b'+').unwrap_or_default(),
                        context: model::tag_value(&t.text, b'@').unwrap_or_default(),
                        focus: true,
                        is_new: false,
                    });
                }
            }
            Action::Delete(idx) => {
                if idx < self.lines.len() {
                    self.lines.remove(idx);
                }
                self.shift_edit(idx);
                self.save_now();
            }
            Action::Add => {
                let date = chrono::Local::now().format("%Y-%m-%d").to_string();
                self.lines.push(Line::Task(Task {
                    done: false,
                    prio: 0,
                    date: Some(date),
                    text: String::new(),
                }));
                let idx = self.lines.len() - 1;
                self.edit = Some(EditState {
                    idx,
                    text: String::new(),
                    project: String::new(),
                    context: String::new(),
                    focus: true,
                    is_new: true,
                });
                self.save_now();
            }
            Action::Commit => self.commit_edit(),
            Action::Cancel => self.cancel_edit(),
        }
    }

    /// Правилька индекса открытой правки после удаления строки.
    fn shift_edit(&mut self, removed: usize) {
        match self.edit.as_ref().map(|e| e.idx) {
            Some(e) if e == removed => self.edit = None,
            Some(e) if e > removed => {
                if let Some(ed) = self.edit.as_mut() {
                    ed.idx -= 1;
                }
            }
            _ => {}
        }
    }

    fn commit_edit(&mut self) {
        let Some(e) = self.edit.take() else {
            return;
        };
        let base = e.text.trim();
        let merged = model::set_tag(&model::set_tag(base, b'+', &e.project), b'@', &e.context);
        if merged.is_empty() && e.is_new {
            // Новая строка осталась пустой — правка отменяется целиком.
            if e.idx < self.lines.len() {
                self.lines.remove(e.idx);
            }
        } else if let Some(Line::Task(t)) = self.lines.get_mut(e.idx) {
            t.text = merged;
        }
        self.save_now();
    }

    fn cancel_edit(&mut self) {
        let Some(e) = self.edit.take() else {
            return;
        };
        if e.is_new && e.idx < self.lines.len() {
            self.lines.remove(e.idx);
            self.save_now();
        }
    }

    /// Истечение подтверждения на экране.
    fn tick_flash(&mut self, ui: &Ui) {
        if let Some((_, at)) = self.flash {
            let left = FLASH_SECS - at.elapsed().as_secs_f32();
            if left <= 0.0 {
                self.flash = None;
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f32(left));
            }
        }
    }
}

impl eframe::App for TodoApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Смена системной темы: применяем и просим перерисовку — палитра
        // и виджеты обновятся на следующем кадре.
        while let Ok(theme) = self.theme_rx.try_recv() {
            ui.ctx().set_theme(theme);
            ui.ctx().request_repaint();
        }
        self.pal = Palette::from_dark(ui.visuals().dark_mode);

        // Треть окна слева — под папки; дальше пользователь может тянуть.
        let third = (ui.available_width() / 3.0).clamp(200.0, 560.0);
        egui::Panel::left("folders")
            .default_size(third)
            .min_size(200.0)
            .show(ui, |ui| self.left_panel(ui));
        egui::CentralPanel::default().show(ui, |ui| self.right_panel(ui));

        self.tick_flash(ui);
    }

    fn on_exit(&mut self) {
        // Обычно всё уже на диске (каждое изменение пишется сразу),
        // это — последний шанс для незаписанного.
        self.save_now();
    }
}

/// Ячейка заголовка: имя поля и индикатор направления сортировки.
fn header_cell(
    ui: &mut Ui,
    w: f32,
    col: Column,
    sort: Option<Sort>,
    pal: Palette,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, HEADER_H), Sense::click());
    if ui.is_rect_visible(rect) {
        let active = sort.is_some_and(|s| s.col == col);
        let color = if active {
            pal.accent
        } else if resp.hovered() {
            pal.text
        } else {
            pal.muted
        };
        ui.painter().text(
            rect.left_center() + Vec2::new(4.0, 0.0),
            Align2::LEFT_CENTER,
            col.title(),
            FontId::proportional(12.0),
            color,
        );
        if active {
            let up = sort.map(|s| s.asc).unwrap_or(true);
            let arrow = Rect::from_center_size(
                pos2(rect.right() - 9.0, rect.center().y),
                Vec2::splat(10.0),
            );
            icons::sort_arrow(ui.painter(), arrow, up, color);
        }
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, pal.border),
        );
    }
    resp.clicked()
}

/// Один узел дерева папок. Возвращает папку, если по ней кликнули.
fn node_ui(
    ui: &mut Ui,
    node: &Node,
    open: Option<&Path>,
    depth: usize,
    pal: Palette,
) -> Option<PathBuf> {
    let file = node.path.join(FILE_NAME);
    let selected = open == Some(file.as_path());
    let id = ui.make_persistent_id(&node.path);
    // Развёрнутыми по умолчанию: верхний уровень и ветка открытого списка.
    let default_open = depth == 0 || open.is_some_and(|p| p.starts_with(&node.path));
    let state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        id,
        default_open,
    );

    let mut clicked: Option<PathBuf> = None;
    let header = state.show_header(ui, |ui| {
        ui.add_space(depth as f32 * 14.0);
        if node.has_todo {
            let mut text = RichText::new(&node.name)
                .size(13.5)
                .color(if selected { pal.accent } else { pal.text });
            if selected {
                text = text.strong();
            }
            let r = ui.selectable_label(selected, text);
            let r = r.on_hover_text(file.display().to_string());
            if r.clicked() {
                clicked = Some(file.clone());
            }
        } else {
            ui.label(
                RichText::new(&node.name)
                    .size(13.5)
                    .color(pal.muted),
            );
        }
    });

    header.body(|ui| {
        for child in &node.children {
            if let Some(p) = node_ui(ui, child, open, depth + 1, pal) {
                clicked = Some(p);
            }
        }
    });

    clicked
}
