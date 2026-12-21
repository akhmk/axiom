//! Offline shell catalog. Labels never identify commands or authorize effects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Russian,
    Kazakh,
}

impl Language {
    pub fn cursors(self, count: usize) -> &'static str {
        if self == Self::Russian && !(11..=14).contains(&(count % 100)) {
            match count % 10 {
                1 => return "курсор",
                2..=4 => return "курсора",
                _ => {}
            }
        }
        self.text(Msg::Cursors)
    }

    pub fn parse(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Self::English),
            "ru" => Some(Self::Russian),
            "kk" => Some(Self::Kazakh),
            _ => None,
        }
    }
}

// Keep translations together and require all three strings at compile time.
macro_rules! catalog {
    ($($key:ident: $en:literal, $ru:literal, $kk:literal;)*) => {
        #[derive(Clone, Copy)]
        pub enum Msg { $($key,)* }
        impl Language {
            pub fn text(self,key:Msg)-> &'static str {
                let strings=match key { $(Msg::$key=>[$en,$ru,$kk],)* };
                strings[match self { Self::English=>0,Self::Russian=>1,Self::Kazakh=>2 }]
            }
        }
    }
}
catalog! {
    Editor: "Editor", "Редактор", "Редактор";
    File: "File", "Файл", "Файл";
    Edit: "Edit", "Правка", "Өңдеу";
    Selection: "Selection", "Выделение", "Белгілеу";
    View: "View", "Вид", "Көрініс";
    Help: "Help", "Справка", "Анықтама";
    Context: "Editor actions", "Действия редактора", "Редактор әрекеттері";
    FieldMode: "Input mode", "Режим ввода", "Енгізу режимі";
    New: "New file", "Новый файл", "Жаңа файл";
    Open: "Open file…", "Открыть файл…", "Файлды ашу…";
    Folder: "Open folder…", "Открыть папку…", "Қалтаны ашу…";
    Save: "Save", "Сохранить", "Сақтау";
    SaveAs: "Save as…", "Сохранить как…", "Басқаша сақтау…";
    Close: "Close file", "Закрыть файл", "Файлды жабу";
    Quit: "Quit", "Выйти", "Шығу";
    Undo: "Undo", "Отменить", "Болдырмау";
    Redo: "Redo", "Повторить", "Қайталау";
    Copy: "Copy", "Копировать", "Көшіру";
    Cut: "Cut", "Вырезать", "Қиып алу";
    Paste: "Paste", "Вставить", "Қою";
    All: "Select all", "Выделить всё", "Бәрін белгілеу";
    Word: "Select word", "Выделить слово", "Сөзді белгілеу";
    Line: "Select line", "Выделить строку", "Жолды белгілеу";
    Clear: "Clear extra cursors", "Убрать лишние курсоры", "Артық меңзерлерді жою";
    ZoomIn: "Zoom in", "Увеличить", "Үлкейту";
    ZoomOut: "Zoom out", "Уменьшить", "Кішірейту";
    Blink: "Blink caret", "Мигание курсора", "Меңзерді жыпылықтату";
    Numbers: "Relative numbers", "Относительные номера", "Салыстырмалы нөмірлер";
    About: "About AXIOM", "Об AXIOM", "AXIOM туралы";
    Cancel: "Cancel", "Отмена", "Бас тарту";
    Discard: "Discard changes", "Не сохранять", "Сақтамау";
    Stop: "Cancel task", "Отменить", "Тоқтату";
    Vertical: "Vertical scroll", "Прокрутка по вертикали", "Тік жылжыту";
    Horizontal: "Horizontal scroll", "Прокрутка по горизонтали", "Көлденең жылжыту";
    Filter: "Filter components", "Фильтр компонентов", "Компоненттер сүзгісі";
    Editable: "Editable", "Ввод", "Енгізу";
    ReadOnly: "Read only", "Чтение", "Тек оқу";
    Disabled: "Disabled", "Отключено", "Өшірулі";
    Expand: "Components", "Компоненты", "Компоненттер";
    Item: "Item", "Элемент", "Элемент";
    Compact: "Compact", "Плотно", "Ықшам";
    Balanced: "Balanced", "Обычно", "Қалыпты";
    Dismiss: "Dismiss", "Скрыть", "Жасыру";
    Confirm: "Save changes?", "Сохранить изменения?", "Өзгерістерді сақтау керек пе?";
    CloseDialog: "Close", "Закрыть", "Жабу";
    DiscardDetail: "Discarding changes will lose unsaved edits.", "Несохранённые изменения будут потеряны.", "Сақталмаған өзгерістер жойылады.";
    InfoDetail: "From First Principles.    ·    Native editor", "From First Principles.    ·    Редактор кода", "From First Principles.    ·    Код редакторы";
    Gallery: "Component review", "Галерея компонентов", "Компоненттер галереясы";
    Placeholder: "Component number", "Номер компонента", "Компонент нөмірі";
    Hint: "Enter a number from 1 to 100000", "Введите число от 1 до 100000", "1 мен 100000 аралығындағы санды енгізіңіз";
    Component: "Component", "Компонент", "Компонент";
    Unsaved: " • unsaved", " • не сохранено", " • сақталмады";
    Untitled: "Untitled", "Без имени", "Атаусыз";
    Dirty: "●  Untitled", "●  Без имени", "●  Атаусыз";
    Saving: "Saving…", "Сохранение…", "Сақталуда…";
    Modified: "Modified", "Изменён", "Өзгертілді";
    Saved: "Saved", "Сохранён", "Сақталды";
    Ready: "Ready", "Готово", "Дайын";
    Row: "Ln", "Стр", "Жол";
    Col: "Col", "Стлб", "Баған";
    Cursors: "cursors", "курсоров", "меңзер";
    Restricted: "Folder  ·  Restricted", "Доступ ограничен", "Шектеулі қолжетім";
    Local: "Local", "Локально", "Жергілікті";
    Limit: "One line only • limit 64 UTF-8 bytes", "Одна строка до 64 байт UTF-8", "Бір жол, 64 байтқа дейін (UTF-8)";
    Opening: "Opening file…", "Открытие файла…", "Файл ашылуда…";
    SaveTo: "Save as a new file", "Сохранить в новый файл", "Жаңа файлға сақтау";
    Cancelling: "Cancelling…", "Отмена…", "Тоқтатылуда…";
    Added: "Folder added • restricted access", "Папка добавлена с ограничениями", "Қалта шектеулі режимде қосылды";
    Clipboard: "Clipboard failed • max 1 MiB, no NUL", "Ошибка буфера • до 1 МиБ, без NUL", "Буфер қатесі • 1 МиБ дейін, NUL жоқ";
    Viewport: "Unsupported viewport", "Размер окна не поддерживается", "Терезе өлшеміне қолдау жоқ";
    Graphics: "Graphics unavailable • F5 retry • Ctrl/Cmd+S save", "Ошибка графики • F5 повтор • Ctrl/Cmd+S сохранить", "Графика қатесі • F5 қайталау • Ctrl/Cmd+S сақтау";
    Waiting: "Waiting for storage", "Ожидание записи", "Жазу күтілуде";
    Unavailable: "Action unavailable", "Действие недоступно", "Әрекет қолжетімсіз";
    Blocked: "Action blocked • check access or file state", "Проверьте доступ и состояние файла", "Файл күйін және рұқсатты тексеріңіз";
    OpenFailed: "Open failed • current file retained", "Не удалось открыть. Файл не изменён", "Файл ашылмады. Құжат өзгермеді";
    SaveFailed: "Save failed • check file and permissions", "Не записано. Проверьте права доступа", "Жазылмады. Рұқсатты тексеріңіз";
    Disk: "Save failed • check disk", "Ошибка записи • проверьте диск", "Жазу қатесі • дискіні тексеріңіз";
    Earlier: "Saved earlier version", "Сохранена предыдущая версия", "Алдыңғы нұсқа сақталды";
    Success: "File saved", "Файл сохранён", "Файл сақталды";
}
