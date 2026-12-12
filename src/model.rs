//! Данные списка и формат git-MD.
//!
//! Формат совпадает с CLI [todo-zig](https://github.com/trefas/todo-zig):
//! `- [ ] [!!!] [YYYY-MM-DD] текст с тегами +проект @контекст` — приоритет
//! и дата необязательны, строки чужого формата сохраняются без изменений.

use std::cmp::Ordering;

/// Имя файла списка в папке.
pub const FILE_NAME: &str = ".todo";

/// Задача: то, что отображается строкой со всеми полями.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// Выполнена (`- [x] `) или нет (`- [ ] `).
    pub done: bool,
    /// Приоритет: количество `!` в файле.
    pub prio: u32,
    /// Дата создания `YYYY-MM-DD`, если есть.
    pub date: Option<String>,
    /// Текст целиком, включая теги `+проект` и `@контекст`.
    pub text: String,
}

/// Строка файла.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// Строка формата задачи.
    Task(Task),
    /// Строка чужого формата (заметка, старый todo): сохраняется в файл
    /// как есть, но в списке не отображается — так же, как в `todo list`.
    Other(String),
}

impl Line {
    pub fn render(&self) -> String {
        match self {
            Line::Task(t) => t.render(),
            Line::Other(s) => s.clone(),
        }
    }

    pub fn as_task(&self) -> Option<&Task> {
        match self {
            Line::Task(t) => Some(t),
            Line::Other(_) => None,
        }
    }
}

impl Task {
    /// Строка в формате файла.
    pub fn render(&self) -> String {
        let mut s = String::with_capacity(self.text.len() + 16);
        s.push_str(if self.done { "- [x] " } else { "- [ ] " });
        for _ in 0..self.prio {
            s.push('!');
        }
        if self.prio > 0 {
            s.push(' ');
        }
        if let Some(d) = &self.date {
            s.push_str(d);
            s.push(' ');
        }
        s.push_str(&self.text);
        s
    }
}

/// Форма `YYYY-MM-DD`: цифры на местах, месяц 01–12, день 01–31.
/// Полная календарная проверка не нужна: файл пишется самой программой.
fn is_date(s: &[u8]) -> bool {
    if s.len() != 10 {
        return false;
    }
    for (i, &c) in s.iter().enumerate() {
        if i == 4 || i == 7 {
            if c != b'-' {
                return false;
            }
        } else if !c.is_ascii_digit() {
            return false;
        }
    }
    let num = |a: usize, b: usize| {
        std::str::from_utf8(&s[a..b])
            .ok()
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(0)
    };
    (1..=12).contains(&num(5, 7)) && (1..=31).contains(&num(8, 10))
}

/// Разбор одной строки. `None` — строка не задача, она сохранится как есть.
pub fn parse_line(l: &str) -> Option<Task> {
    let b = l.as_bytes();
    if b.len() < 6 {
        return None;
    }
    if b[0] != b'-' || b[1] != b' ' || b[2] != b'[' || b[4] != b']' || b[5] != b' ' {
        return None;
    }
    let done = match b[3] {
        b' ' => false,
        b'x' | b'X' => true, // git-MD допускает и заглавный X
        _ => return None,
    };

    // Префикс ASCII-безопасен: граница среза не может порвать UTF-8.
    let mut rest = &l[6..];
    let mut prio = 0u32;
    while rest.starts_with('!') {
        prio += 1;
        rest = &rest[1..];
    }
    if prio > 0 && rest.starts_with(' ') {
        rest = &rest[1..];
    }

    // Дата — только если за ней пробел: «- [ ] 2026-12-11» целиком остаётся
    // текстом, а не задачей с пустым текстом.
    let mut date = None;
    if rest.len() >= 11 && rest.as_bytes()[10] == b' ' && is_date(&rest.as_bytes()[..10]) {
        date = Some(rest[..10].to_string());
        rest = &rest[11..];
    }
    Some(Task {
        done,
        prio,
        date,
        text: rest.to_string(),
    })
}

/// Разбор содержимого файла. Пустые строки сохраняются как [`Line::Other`],
/// `\r` отсекается (`str::lines`), остальное пишется обратно без изменений.
pub fn parse_file(data: &str) -> Vec<Line> {
    data.lines()
        .map(|l| match parse_line(l) {
            Some(t) => Line::Task(t),
            None => Line::Other(l.to_string()),
        })
        .collect()
}

/// Сборка файла: каждая строка с `\\n` (формат LF, как у CLI).
pub fn render_file(lines: &[Line]) -> String {
    let mut out = String::new();
    for l in lines {
        out.push_str(&l.render());
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------------
// Теги: слово, начинающееся с + или @, за которым сразу стоит буква.
// Маркер должен стоять в начале слова — после пробела или в начале текста,
// поэтому user@mail.ru, a+b@c.ru и «+1 к счёту» тегами не считаются.
// ---------------------------------------------------------------------------

fn is_tag_letter(b: u8) -> bool {
    b.is_ascii_alphabetic() || b >= 0x80
}

fn is_tag_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b >= 0x80
}

/// Диапазон байтов первого тега с маркером `+` или `@`.
fn find_tag(text: &str, marker: u8) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    for i in 0..b.len() {
        let word_start = i == 0 || b[i - 1].is_ascii_whitespace();
        if word_start && b[i] == marker && i + 1 < b.len() && is_tag_letter(b[i + 1]) {
            let mut end = i + 2;
            while end < b.len() && is_tag_char(b[end]) {
                end += 1;
            }
            return Some((i, end));
        }
    }
    None
}

/// Значение первого тега с маркером без самого маркера: `+Дом` → `Дом`.
pub fn tag_value(text: &str, marker: u8) -> Option<String> {
    find_tag(text, marker).map(|(s, e)| text[s + 1..e].to_string())
}

/// Оставляет от поля тега только первый «словообразный» кусок: убирает
/// пробелы, ведущий маркер и всё, что не входит в тег по формату.
fn sanitize_tag(value: &str) -> String {
    let word = value.split_whitespace().next().unwrap_or("");
    let word = word.trim_start_matches(['+', '@']);
    word.chars()
        .filter(|&c| !c.is_ascii() || c.is_ascii_alphanumeric() || c == '_' || c == '-')
        .collect()
}

/// Ставит (значение непустое) или снимает (значение пустое) первый тег
/// с маркером, не трогая остальной текст.
pub fn set_tag(text: &str, marker: u8, value: &str) -> String {
    let value = sanitize_tag(value);
    if let Some((s, e)) = find_tag(text, marker) {
        if value.is_empty() {
            // Убираем тег и пробел перед ним, если он есть.
            let mut start = s;
            if start > 0 && text.as_bytes()[start - 1] == b' ' {
                start -= 1;
            }
            let mut out = String::with_capacity(text.len());
            out.push_str(&text[..start]);
            out.push_str(&text[e..]);
            return out;
        }
        let mut out = String::with_capacity(text.len() + value.len());
        out.push_str(&text[..s]);
        out.push(marker as char);
        out.push_str(&value);
        out.push_str(&text[e..]);
        return out;
    }
    if value.is_empty() {
        return text.to_string();
    }
    let mut out = text.to_string();
    if !out.is_empty() && !out.ends_with(' ') {
        out.push(' ');
    }
    out.push(marker as char);
    out.push_str(&value);
    out
}

// ---------------------------------------------------------------------------
// Сортировка списка по клику на имя поля.
// ---------------------------------------------------------------------------

/// Колонка заголовка списка.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Status,
    Priority,
    Text,
    Project,
    Context,
}

impl Column {
    pub const ALL: [Column; 5] = [
        Column::Status,
        Column::Priority,
        Column::Text,
        Column::Project,
        Column::Context,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Column::Status => "Статус",
            Column::Priority => "Приоритет",
            Column::Text => "Текст",
            Column::Project => "Проект",
            Column::Context => "Контекст",
        }
    }

    /// Направление при первом клике: активные выше выполненных, приоритет
    /// по умолчанию — по убыванию (сначала срочные), текст — по алфавиту.
    pub fn default_asc(self) -> bool {
        !matches!(self, Column::Priority)
    }
}

/// Выбранная сортировка: колонка и направление (по возрастанию ключа).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub col: Column,
    pub asc: bool,
}

/// Индексы строк-задач в порядке сортировки. `None` — порядок файла.
/// Равные ключи не перемешиваются: порядок в файле сохраняется.
pub fn sorted_task_indices(lines: &[Line], sort: Option<Sort>) -> Vec<usize> {
    let mut idx: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l, Line::Task(_)))
        .map(|(i, _)| i)
        .collect();

    let Some(s) = sort else { return idx };
    let key = |i: usize| -> (bool, u32, String, String, String) {
        let t = lines[i].as_task().expect("только задачи в индексах");
        (
            t.done,
            t.prio,
            t.text.to_lowercase(),
            tag_value(&t.text, b'+').unwrap_or_default().to_lowercase(),
            tag_value(&t.text, b'@').unwrap_or_default().to_lowercase(),
        )
    };
    idx.sort_by(|&a, &b| {
        let (da, pa, ta, ja, ka) = key(a);
        let (db, pb, tb, jb, kb) = key(b);
        let ord = match s.col {
            Column::Status => da.cmp(&db),
            Column::Priority => pa.cmp(&pb),
            Column::Text => ta.cmp(&tb),
            Column::Project => ja.cmp(&jb),
            Column::Context => ka.cmp(&kb),
        };
        let ord = if s.asc { ord } else { ord.reverse() };
        // sort_by стабильный: равные ключи остаются в порядке файла.
        ord.then(Ordering::Equal)
    });
    idx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Task {
        parse_line(s).expect("строка должна разобраться как задача")
    }

    #[test]
    fn обычная_задача_без_приоритета() {
        let task = t("- [ ] Купить хлеб");
        assert!(!task.done);
        assert_eq!(task.prio, 0);
        assert_eq!(task.date, None);
        assert_eq!(task.text, "Купить хлеб");
    }

    #[test]
    fn приоритет_и_дата_разбираются_как_в_cli() {
        let task = t("- [ ] !! 2026-12-11 Позвонить маме +Семья @телефон");
        assert!(!task.done);
        assert_eq!(task.prio, 2);
        assert_eq!(task.date.as_deref(), Some("2026-12-11"));
        assert_eq!(task.text, "Позвонить маме +Семья @телефон");

        let done = t("- [x] 2026-12-10 Купить хлеб +Дом");
        assert!(done.done);
        assert_eq!(done.prio, 0);
        assert_eq!(done.date.as_deref(), Some("2026-12-10"));
    }

    #[test]
    fn невалидная_дата_остаётся_текстом() {
        let task = t("- [ ] 2026-13-45 тест");
        assert_eq!(task.date, None);
        assert_eq!(task.text, "2026-13-45 тест");

        // За датой нет пробела — это текст, а не задача с пустым текстом.
        let task = t("- [ ] 2026-12-11");
        assert_eq!(task.date, None);
        assert_eq!(task.text, "2026-12-11");
    }

    #[test]
    fn строки_чужого_формата_не_задачи() {
        assert!(parse_line("  старый формат").is_none());
        assert!(parse_line("просто текст").is_none());
        assert!(parse_line("- [?] не тот символ").is_none());
        assert!(parse_line("- [ ]").is_none());
        assert!(parse_line("- [X] заглавный").unwrap().done);
    }

    #[test]
    fn round_trip_всех_форм() {
        for src in [
            "- [ ] Купить хлеб",
            "- [x] !! 2026-12-10 Сдать отчёт +Работа @дом",
            "- [ ] 2026-12-11 ",
            "- [ ] ",
            "- [ ] 5 2026-12-11 много восклицательных",
        ] {
            let line = Line::Task(t(src));
            assert_eq!(line.render(), src, "строка {src:?} должна восстановиться");
        }
    }

    #[test]
    fn файл_сохраняет_чужие_строки() {
        // Пустая строка тоже сохраняется: \r\n\r\n — это задача, пустая
        // строка и заметка.
        let data = "- [ ] Хлеб\r\n\r\nзаметка\n- [x] Молоко\n";
        let lines = parse_file(data);
        assert_eq!(lines.len(), 4);
        assert!(matches!(&lines[1], Line::Other(s) if s.is_empty()));
        assert!(matches!(&lines[2], Line::Other(s) if s == "заметка"));
        assert_eq!(render_file(&lines), "- [ ] Хлеб\n\nзаметка\n- [x] Молоко\n");
    }

    #[test]
    fn теги_распознаются_только_в_начале_слова() {
        assert_eq!(
            tag_value("Позвонить +Семья @телефон", b'+').as_deref(),
            Some("Семья")
        );
        assert_eq!(
            tag_value("Позвонить +Семья @телефон", b'@').as_deref(),
            Some("телефон")
        );
        assert_eq!(
            tag_value("написать на user@mail.ru и a+b@c.ru, +1 к счёту", b'+'),
            None
        );
        assert_eq!(tag_value("дом@офис work+home", b'@'), None);
        assert_eq!(
            tag_value("+Начать день и @домашний_офис.", b'@').as_deref(),
            Some("домашний_офис")
        );
    }

    #[test]
    fn set_tag_заменяет_первый_тег() {
        assert_eq!(set_tag("Купить хлеб +Дом", b'+', "Сад"), "Купить хлеб +Сад");
        assert_eq!(set_tag("Купить хлеб +Дом", b'+', ""), "Купить хлеб");
        assert_eq!(
            set_tag("Купить хлеб +Дом @дом", b'@', "дача"),
            "Купить хлеб +Дом @дача"
        );
        // Нового тега в тексте нет — добавляем в конец.
        assert_eq!(set_tag("Купить хлеб", b'+', "Дом"), "Купить хлеб +Дом");
        // Пустое значение и отсутствующий тег — текст не меняется.
        assert_eq!(set_tag("Купить хлеб", b'+', ""), "Купить хлеб");
        // Поле ввода с мусором очищается до чистого тега: берётся первое
        // слово, маркер и запятая отбрасываются.
        assert_eq!(
            set_tag("Купить хлеб", b'+', " +Дом, срочно "),
            "Купить хлеб +Дом"
        );
    }

    #[test]
    fn сортировка_по_полям_стабильна() {
        let lines = vec![
            Line::Task(Task {
                done: false,
                prio: 1,
                date: None,
                text: "б".into(),
            }),
            Line::Task(Task {
                done: true,
                prio: 3,
                date: None,
                text: "а".into(),
            }),
            Line::Task(Task {
                done: false,
                prio: 3,
                date: None,
                text: "в +Проект".into(),
            }),
            Line::Other("заметка".into()),
        ];
        // По умолчанию порядок файла, чужие строки не участвуют.
        assert_eq!(sorted_task_indices(&lines, None), vec![0, 1, 2]);
        // Приоритет по умолчанию — по убыванию.
        assert_eq!(
            sorted_task_indices(
                &lines,
                Some(Sort {
                    col: Column::Priority,
                    asc: false
                })
            ),
            vec![1, 2, 0]
        );
        // Статус: активные выше выполненных.
        assert_eq!(
            sorted_task_indices(
                &lines,
                Some(Sort {
                    col: Column::Status,
                    asc: true
                })
            ),
            vec![0, 2, 1]
        );
        // Текст по алфавиту, равные ключи не перемешиваются.
        assert_eq!(
            sorted_task_indices(
                &lines,
                Some(Sort {
                    col: Column::Text,
                    asc: true
                })
            ),
            vec![1, 0, 2]
        );
        // Проект: строка с тегом — первой.
        assert_eq!(
            sorted_task_indices(
                &lines,
                Some(Sort {
                    col: Column::Project,
                    asc: false
                })
            ),
            vec![2, 0, 1]
        );
    }
}
