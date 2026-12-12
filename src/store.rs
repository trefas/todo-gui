//! Файлы списков: чтение, атомарная запись и поиск папок с `.todo`.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::model::{self, Line, FILE_NAME};

/// Максимальная глубина обхода домашнего каталога (0 — сам дом).
const MAX_DEPTH: usize = 5;
/// Сколько записей файловой системы посмотреть за один поиск: ограничивает
/// время старта на больших домашних каталогах.
const MAX_ENTRIES: usize = 40_000;

/// Домашний каталог (`$HOME`).
pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Глобальный список CLI todo-zig: `$XDG_DATA_HOME/todo/.todo`
/// (по умолчанию `~/.local/share/todo/.todo`).
pub fn global_list_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".local/share"));
    base.join("todo").join(FILE_NAME)
}

/// Чтение списка. Строки чужого формата попадают как [`Line::Other`].
pub fn load(path: &Path) -> io::Result<Vec<Line>> {
    let data = fs::read(path)?;
    Ok(model::parse_file(&String::from_utf8_lossy(&data)))
}

/// Атомарное сохранение: содержимое пишется во временный файл рядом с
/// целевым, сбрасывается на диск и переименовывается. Если процесс упадёт
/// посреди записи, старый файл останется целым — на этом держится защита
/// от потери данных при аварийном выходе.
///
/// Права существующего файла переносятся на временный, иначе rename
/// подставит права по умолчанию (0600 стало бы 0644).
pub fn save(path: &Path, lines: &[Line]) -> io::Result<()> {
    let content = model::render_file(lines);
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // Папки может не быть у нового глобального списка — создаём на лету.
    fs::create_dir_all(dir)?;
    // Имя содержит pid: параллельные запуски не перетрут чужой временный файл.
    let tmp = dir.join(format!(".{FILE_NAME}.{}.tmp", std::process::id()));
    let perms = fs::metadata(path).ok().map(|m| m.permissions());

    let write = || -> io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?; // данные на диске до rename — иначе rename может их обогнать
        Ok(())
    };
    if let Err(err) = write() {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if let Some(p) = perms {
        let _ = fs::set_permissions(&tmp, p);
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

/// Создаёт пустой список. Существующий файл не трогается — только открывается.
pub fn create(path: &Path) -> io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    save(path, &[])
}

// ---------------------------------------------------------------------------
// Поиск папок с файлом .todo в домашнем каталоге.
// ---------------------------------------------------------------------------

/// Узел дерева папок слева.
#[derive(Debug)]
pub struct Node {
    pub path: PathBuf,
    /// Отображаемое имя; у корня — «~».
    pub name: String,
    /// Есть ли в самой папке файл `.todo` (такие папки открываются кликом).
    pub has_todo: bool,
    /// Только ветки, ведущие к спискам (пустые ветки отсекаются).
    pub children: Vec<Node>,
}

/// Обход домашнего каталога: остаются папки, где есть `.todo` или который
/// ведёт к нему. `None` — списков нигде нет.
///
/// Скрытые папки и символические ссылки не обходятся: первые обычно
/// служебные (`.cache`, `.git`), вторые могут закольцеваться.
pub fn scan_home(home: &Path) -> Option<Node> {
    let mut budget = MAX_ENTRIES;
    let root = scan_dir(home, 0, &mut budget)?;
    if !root.has_todo && root.children.is_empty() {
        None
    } else {
        Some(root)
    }
}

fn scan_dir(path: &Path, depth: usize, budget: &mut usize) -> Option<Node> {
    if depth > MAX_DEPTH || *budget == 0 {
        return None;
    }
    let mut has_todo = false;
    let mut children = Vec::new();
    let entries = fs::read_dir(path).ok()?;
    for entry in entries.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if &*name == FILE_NAME {
            has_todo = true;
            continue;
        }
        if name.starts_with('.') {
            continue;
        }
        // file_type() не следует по ссылкам: symlink-папки просто пропускаются.
        match entry.file_type() {
            Ok(ft) if ft.is_dir() => {
                if let Some(child) = scan_dir(&entry.path(), depth + 1, budget) {
                    children.push(child);
                }
            }
            _ => {}
        }
    }
    if !has_todo && children.is_empty() {
        return None;
    }
    children.sort_by_key(|a| a.name.to_lowercase());
    let name = if depth == 0 {
        "~".to_string()
    } else {
        path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    Some(Node {
        path: path.to_path_buf(),
        name,
        has_todo,
        children,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Временный каталог с уникальным именем — без сторонних зависимостей.
    fn tmp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("todo-gui-test-{}-{}", tag, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_права_и_чужие_строки() {
        let dir = tmp_dir("round");
        let path = dir.join(FILE_NAME);
        // Файл уже существует с правами 0600 — они должны пережить сохранение.
        fs::write(&path, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o600);
            fs::set_permissions(&path, perms).unwrap();
        }

        let lines =
            model::parse_file("- [ ] Хлеб\nзаметка не из формата\n- [x] !! 2026-12-10 Молоко\n");
        save(&path, &lines).unwrap();
        assert_eq!(load(&path).unwrap(), lines);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
            assert_eq!(mode, 0o600, "права файла должны сохраняться");
        }

        // Временный файл не остался.
        let entries: Vec<_> = fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(entries.len(), 1);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn сохранение_пустого_списка_создаёт_файл() {
        let dir = tmp_dir("empty");
        let path = dir.join(FILE_NAME);
        create(&path).unwrap();
        assert!(path.is_file());
        assert!(load(&path).unwrap().is_empty());
        // Повторное создание существующий файл не затирает.
        save(&path, model::parse_file("- [ ] не трогать\n").as_slice()).unwrap();
        create(&path).unwrap();
        assert_eq!(load(&path).unwrap().len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn поиск_папок_оставляет_только_ветки_с_todo() {
        let dir = tmp_dir("scan");
        // Папка без списка и папка со списком на вложенном уровне.
        fs::create_dir_all(dir.join("пусто/ещё-пусто")).unwrap();
        fs::create_dir_all(dir.join("проекты/важное")).unwrap();
        fs::write(dir.join("проекты/важное").join(FILE_NAME), "").unwrap();
        // Скрытая папка со списком не показывается.
        fs::create_dir_all(dir.join(".скрытая")).unwrap();
        fs::write(dir.join(".скрытая").join(FILE_NAME), "").unwrap();

        let tree = scan_home(&dir).expect("список найден");
        assert!(!tree.has_todo);
        assert_eq!(tree.children.len(), 1, "остаётся только ветка с списком");
        let project = &tree.children[0];
        assert_eq!(project.name, "проекты");
        assert!(!project.has_todo);
        assert_eq!(project.children.len(), 1);
        let important = &project.children[0];
        assert_eq!(important.name, "важное");
        assert!(important.has_todo);
        assert!(important.children.is_empty());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn пустой_дом_без_списков_не_строит_дерево() {
        let dir = tmp_dir("blank");
        assert!(scan_home(&dir).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn глобальный_путь_следует_за_xdg() {
        // В тестах XDG_DATA_HOME может быть не задан — путь всё равно
        // абсолютный и заканчивается на todo/.todo.
        let p = global_list_path();
        assert!(p.is_absolute());
        assert_eq!(p.file_name().unwrap(), FILE_NAME);
        assert_eq!(p.parent().unwrap().file_name().unwrap(), "todo");
    }
}
