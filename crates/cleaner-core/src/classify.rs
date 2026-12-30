//! What a file or folder is, in plain Ukrainian, and how safe it is to clean.
//!
//! The answer comes from rules kept as data: where the thing lies on the drive (`C:\Windows`,
//! a browser's cache, a Steam library…), what a folder is called wherever it lies (`node_modules`,
//! `.git`) and, for files, the extension. Only a label: nothing here deletes anything. When nothing
//! matches, the answer is "unknown", never a guess.

use serde::Serialize;

/// How safe it is to clean, as the four marks of the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Safety {
    /// Green, «Можна прибрати»: Windows or the program makes it again, or it is plain leftovers.
    Safe,
    /// Yellow, «Подивись сам»: only the person knows whether it is still needed.
    Review,
    /// Red, «Не чіпати»: Windows or installed programs need it.
    Keep,
    /// Grey, «Невідомо».
    Unknown,
}

/// What kind of thing it is; the map colours by this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    System,
    Programs,
    Games,
    Video,
    Music,
    Pictures,
    Documents,
    Archives,
    Installers,
    Cache,
    Temp,
    Personal,
    Other,
}

/// The answer for one file or folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Class {
    pub kind: Kind,
    pub safety: Safety,
    /// One or two short sentences in Ukrainian: what it is and what to do with it.
    pub what: &'static str,
}

/// A rule for a place on the drive. `pattern` is folder names from the drive's top, `*` for any
/// one name (a user's own folder) and `Name*` for any name starting so, compared without regard to
/// case as Windows does.
struct PlaceRule {
    pattern: &'static [&'static str],
    /// Only the place itself, not what lies inside it.
    exact: bool,
    /// `None`: the place says how safe it is, the file's extension says what it is.
    kind: Option<Kind>,
    safety: Safety,
    what: &'static str,
    /// The place is dealt with as a whole, so nothing inside it is judged on its own (a Keep place
    /// always is): the Recycle Bin, a previous Windows.
    whole: bool,
    /// Keep this sentence even when the file's extension says what it is (OneDrive's warning).
    own_words: bool,
}

const fn place(
    pattern: &'static [&'static str],
    kind: Kind,
    safety: Safety,
    what: &'static str,
) -> PlaceRule {
    PlaceRule {
        pattern,
        exact: false,
        kind: Some(kind),
        safety,
        what,
        whole: false,
        own_words: false,
    }
}

const fn only(
    pattern: &'static [&'static str],
    kind: Kind,
    safety: Safety,
    what: &'static str,
) -> PlaceRule {
    PlaceRule {
        pattern,
        exact: true,
        kind: Some(kind),
        safety,
        what,
        whole: false,
        own_words: false,
    }
}

const fn personal(pattern: &'static [&'static str], what: &'static str) -> PlaceRule {
    PlaceRule {
        pattern,
        exact: false,
        kind: None,
        safety: Safety::Review,
        what,
        whole: false,
        own_words: false,
    }
}

/// A cache its program makes again.
const fn cache(pattern: &'static [&'static str], what: &'static str) -> PlaceRule {
    place(pattern, Kind::Cache, Safety::Safe, what)
}

/// A place that is handled only as a whole, through Windows or the Recycle Bin.
const fn whole(
    pattern: &'static [&'static str],
    kind: Kind,
    safety: Safety,
    what: &'static str,
) -> PlaceRule {
    PlaceRule {
        whole: true,
        ..place(pattern, kind, safety, what)
    }
}

/// A cache that is safe to empty only from inside its program: it lies together with things the person
/// asked to keep, or Windows holds it open all the time.
pub(crate) struct SelfCleaned {
    pub title: &'static str,
    rule: PlaceRule,
}

impl SelfCleaned {
    pub fn pattern(&self) -> &'static [&'static str] {
        self.rule.pattern
    }

    pub fn how(&self) -> &'static str {
        self.rule.what
    }
}

const fn self_cleaned(
    title: &'static str,
    pattern: &'static [&'static str],
    how: &'static str,
) -> SelfCleaned {
    SelfCleaned {
        title,
        rule: place(pattern, Kind::Cache, Safety::Keep, how),
    }
}

const SPOTIFY: &str = "Пісні, які Spotify тримає на диску, разом із завантаженими для офлайну. Прибирай у Spotify: Налаштування → Сховище → Очистити кеш, тоді завантажене лишиться.";
const CAPCUT: &str = "Попередні перегляди й завантажені ефекти CapCut. Прибирай у самому CapCut: Налаштування → Кеш. Вручну не варто: чернетки можуть посилатися на ефекти звідси.";
const THUMBNAILS: &str = "Маленькі зображення фото й відео для Провідника. Windows тримає їх відкритими, тож прибирай у Параметрах: Система → Сховище → Тимчасові файли → Ескізи. Потім вони створяться знову.";

pub(crate) const SELF_CLEANED: &[SelfCleaned] = &[
    self_cleaned(
        "Spotify",
        &["Users", "*", "AppData", "Local", "Spotify", "Storage"],
        SPOTIFY,
    ),
    self_cleaned(
        "Spotify",
        &["Users", "*", "AppData", "Local", "Spotify", "Data"],
        SPOTIFY,
    ),
    // The one from the Microsoft Store.
    self_cleaned(
        "Spotify",
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Packages",
            "SpotifyAB.SpotifyMusic_*",
            "LocalCache",
            "Spotify",
        ],
        SPOTIFY,
    ),
    self_cleaned(
        "CapCut",
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "CapCut",
            "User Data",
            "Cache",
        ],
        CAPCUT,
    ),
    self_cleaned(
        "Мініатюри Windows",
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Microsoft",
            "Windows",
            "Explorer",
            "thumbcache_*",
        ],
        THUMBNAILS,
    ),
];

const BROWSER_CACHE: &str = "Кеш браузера: збережені сторінки, щоб відкривати їх швидше. Можна прибрати, браузер завантажить знову.";
const APP_CACHE: &str = "Кеш програми. Можна прибрати: програма створить його знову, твої дані й налаштування лишаться.";
const TELEGRAM_CACHE: &str = "Кеш Telegram: фото й відео з чатів, які ти вже переглядав. Можна прибрати, коли Telegram закритий: він завантажить їх знову, чати й вхід лишаться.";
const SHADER_CACHE: &str = "Кеш відеокарти для ігор і програм. Можна прибрати, перший запуск ігор після цього буде трохи довшим.";
const PACKAGE_CACHE: &str = "Завантажені пакети для програмування (npm, pip та інші). Можна прибрати, за потреби завантажаться знову.";
const ADOBE_CACHE: &str = "Кеш відео з Premiere Pro та After Effects. Можна прибрати, програма створить його знову, коли відкриєш проєкт.";
const STEAM: &str = "Ігри зі Steam. Видаляй їх через сам Steam.";
const PROGRAMS: &str = "Встановлені програми. Видаляй їх через Параметри → Програми, а не вручну.";
const YOUR_FILES: &str = "Твої файли: що з них потрібне, вирішуєш ти.";

/// The places, most general first; the longest pattern that fits wins.
const PLACES: &[PlaceRule] = &[
    // The top of every drive.
    place(
        &["Windows"],
        Kind::System,
        Safety::Keep,
        "Сама Windows. Не чіпати.",
    ),
    place(
        &["Windows", "WinSxS"],
        Kind::System,
        Safety::Keep,
        "Сховище компонентів Windows. Зменшує його лише сама Windows, вручну не видаляти.",
    ),
    place(
        &["Windows", "Installer"],
        Kind::System,
        Safety::Keep,
        "Файли, якими програми оновлюються й видаляються. Вручну не видаляти.",
    ),
    place(
        &["Windows", "Temp"],
        Kind::Temp,
        Safety::Safe,
        "Тимчасові файли Windows. Можна прибрати.",
    ),
    only(
        &["Windows", "Temp"],
        Kind::Temp,
        Safety::Review,
        "Папка тимчасових файлів Windows. Саму папку лишити, прибирати можна її вміст.",
    ),
    whole(
        &["Windows", "SoftwareDistribution", "Download"],
        Kind::Temp,
        Safety::Review,
        "Завантажені оновлення Windows. Прибирає їх сама Windows.",
    ),
    whole(
        &["Windows.old"],
        Kind::System,
        Safety::Review,
        "Попередня Windows після оновлення. Прибирається в Параметрах → Система → Сховище.",
    ),
    whole(
        &["$Windows.~BT"],
        Kind::Temp,
        Safety::Review,
        "Залишки оновлення Windows. Прибирає їх сама Windows.",
    ),
    whole(
        &["$Windows.~WS"],
        Kind::Temp,
        Safety::Review,
        "Залишки оновлення Windows. Прибирає їх сама Windows.",
    ),
    place(&["Program Files"], Kind::Programs, Safety::Keep, PROGRAMS),
    place(
        &["Program Files (x86)"],
        Kind::Programs,
        Safety::Keep,
        PROGRAMS,
    ),
    place(
        &["Program Files", "WindowsApps"],
        Kind::Programs,
        Safety::Keep,
        "Програми з Microsoft Store. Видаляй їх через Параметри → Програми.",
    ),
    place(
        &["Program Files", "Epic Games"],
        Kind::Games,
        Safety::Review,
        "Ігри з Epic Games. Видаляй їх через Epic Games Launcher.",
    ),
    place(
        &["Program Files (x86)", "Steam", "steamapps"],
        Kind::Games,
        Safety::Review,
        STEAM,
    ),
    place(
        &["Program Files", "Steam", "steamapps"],
        Kind::Games,
        Safety::Review,
        STEAM,
    ),
    place(
        &["ProgramData"],
        Kind::Programs,
        Safety::Keep,
        "Дані програм для всіх користувачів комп'ютера.",
    ),
    whole(
        &["$Recycle.Bin"],
        Kind::Temp,
        Safety::Review,
        "Кошик. Очищай його через сам Кошик.",
    ),
    place(
        &["System Volume Information"],
        Kind::System,
        Safety::Keep,
        "Точки відновлення й службові дані Windows.",
    ),
    place(
        &["Recovery"],
        Kind::System,
        Safety::Keep,
        "Засоби відновлення Windows.",
    ),
    only(
        &["pagefile.sys"],
        Kind::System,
        Safety::Keep,
        "Файл підкачки: Windows тримає тут частину пам'яті. Не чіпати.",
    ),
    only(
        &["swapfile.sys"],
        Kind::System,
        Safety::Keep,
        "Службовий файл підкачки Windows. Не чіпати.",
    ),
    place(
        &["Boot"],
        Kind::System,
        Safety::Keep,
        "Файли запуску Windows. Не чіпати.",
    ),
    place(
        &["EFI"],
        Kind::System,
        Safety::Keep,
        "Файли запуску комп'ютера. Не чіпати.",
    ),
    only(
        &["bootmgr"],
        Kind::System,
        Safety::Keep,
        "Завантажувач Windows. Не чіпати.",
    ),
    only(
        &["BOOTNXT"],
        Kind::System,
        Safety::Keep,
        "Службовий файл запуску Windows. Не чіпати.",
    ),
    place(
        &["Config.Msi"],
        Kind::System,
        Safety::Keep,
        "Службова папка встановлення програм. Не чіпати.",
    ),
    whole(
        &["$WinREAgent"],
        Kind::Temp,
        Safety::Review,
        "Залишки оновлення засобів відновлення. Прибирає їх сама Windows.",
    ),
    whole(
        &["$SysReset"],
        Kind::Temp,
        Safety::Review,
        "Залишки скидання Windows. Прибирає їх сама Windows.",
    ),
    only(
        &["hiberfil.sys"],
        Kind::System,
        Safety::Keep,
        "Файл сну (гібернації). Зникає, лише коли сон вимкнено в самій Windows. Вручну не видаляти.",
    ),
    // Users' folders.
    only(
        &["Users"],
        Kind::Personal,
        Safety::Keep,
        "Профілі всіх користувачів комп'ютера.",
    ),
    only(
        &["Users", "*"],
        Kind::Personal,
        Safety::Keep,
        "Профіль користувача. Цілком не видаляти, лише окремі речі всередині.",
    ),
    place(
        &["Users", "*", "AppData"],
        Kind::Programs,
        Safety::Keep,
        "Налаштування й дані програм. Тут прибирають лише кеші й тимчасові файли.",
    ),
    place(
        &["Users", "*", "AppData", "Local", "Temp"],
        Kind::Temp,
        Safety::Safe,
        "Тимчасові файли програм. Можна прибрати, а відкриті зараз просто не видаляться.",
    ),
    only(
        &["Users", "*", "AppData", "Local", "Temp"],
        Kind::Temp,
        Safety::Review,
        "Папка тимчасових файлів програм. Саму папку лишити, прибирати можна її вміст.",
    ),
    place(
        &["Users", "*", "AppData", "Local", "CrashDumps"],
        Kind::Temp,
        Safety::Safe,
        "Звіти про збої програм. Для роботи не потрібні.",
    ),
    place(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Microsoft",
            "Windows",
            "WER",
            "ReportArchive",
        ],
        Kind::Temp,
        Safety::Safe,
        "Звіти про збої програм. Для роботи не потрібні.",
    ),
    place(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Microsoft",
            "Windows",
            "WER",
            "ReportQueue",
        ],
        Kind::Temp,
        Safety::Safe,
        "Звіти про збої програм. Для роботи не потрібні.",
    ),
    // Caches. The clean-up lets each through only if `clean::is_protected` knows its name too.
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Google",
            "Chrome",
            "User Data",
            "*",
            "Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Google",
            "Chrome",
            "User Data",
            "*",
            "Code Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Google",
            "Chrome",
            "User Data",
            "*",
            "GPUCache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Microsoft",
            "Edge",
            "User Data",
            "*",
            "Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Microsoft",
            "Edge",
            "User Data",
            "*",
            "Code Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Microsoft",
            "Edge",
            "User Data",
            "*",
            "GPUCache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "BraveSoftware",
            "Brave-Browser",
            "User Data",
            "*",
            "Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "BraveSoftware",
            "Brave-Browser",
            "User Data",
            "*",
            "Code Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "BraveSoftware",
            "Brave-Browser",
            "User Data",
            "*",
            "GPUCache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Vivaldi",
            "User Data",
            "*",
            "Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Vivaldi",
            "User Data",
            "*",
            "Code Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Vivaldi",
            "User Data",
            "*",
            "GPUCache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Opera Software",
            "*",
            "Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Local",
            "Opera Software",
            "*",
            "*",
            "Cache",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &[
            "Users", "*", "AppData", "Local", "Mozilla", "Firefox", "Profiles", "*", "cache2",
        ],
        BROWSER_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "discord", "Cache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "discord", "Code Cache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "discord", "GPUCache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "Slack", "Cache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "Slack", "Code Cache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "Slack", "GPUCache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "Code", "Cache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "Code", "Code Cache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "Code", "GPUCache"],
        APP_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Roaming", "Code", "CachedData"],
        APP_CACHE,
    ),
    // A second account is in `user_data#2`.
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Roaming",
            "Telegram Desktop",
            "tdata",
            "user_data*",
            "cache",
        ],
        TELEGRAM_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Roaming",
            "Telegram Desktop",
            "tdata",
            "user_data*",
            "media_cache",
        ],
        TELEGRAM_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "D3DSCache"],
        SHADER_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "NVIDIA", "DXCache"],
        SHADER_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "NVIDIA", "GLCache"],
        SHADER_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "LocalLow", "NVIDIA", "DXCache"],
        SHADER_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "LocalLow",
            "NVIDIA",
            "PerDriverVersion",
            "DXCache",
        ],
        SHADER_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "AMD", "DxCache"],
        SHADER_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "AMD", "DxcCache"],
        SHADER_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "npm-cache"],
        PACKAGE_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "pip", "Cache"],
        PACKAGE_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "Yarn", "Cache"],
        PACKAGE_CACHE,
    ),
    cache(
        &["Users", "*", "AppData", "Local", "NuGet", "v3-cache"],
        PACKAGE_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Roaming",
            "Adobe",
            "Common",
            "Media Cache Files",
        ],
        ADOBE_CACHE,
    ),
    cache(
        &[
            "Users",
            "*",
            "AppData",
            "Roaming",
            "Adobe",
            "Common",
            "Media Cache",
        ],
        ADOBE_CACHE,
    ),
    personal(
        &["Users", "*", "Downloads"],
        "Завантажене з інтернету. Подивись, що з цього ще потрібне.",
    ),
    personal(&["Users", "*", "Desktop"], YOUR_FILES),
    personal(&["Users", "*", "Documents"], YOUR_FILES),
    personal(&["Users", "*", "Pictures"], YOUR_FILES),
    personal(&["Users", "*", "Videos"], YOUR_FILES),
    personal(&["Users", "*", "Music"], YOUR_FILES),
    PlaceRule {
        own_words: true,
        ..personal(
            &["Users", "*", "OneDrive*"],
            "Твої файли в OneDrive. Видалене тут зникне і в хмарі.",
        )
    },
];

/// A rule for a folder with this name, wherever it lies.
struct NameRule {
    name: &'static str,
    class: Class,
}

const NAMES: &[NameRule] = &[
    NameRule {
        name: "node_modules",
        class: Class {
            kind: Kind::Cache,
            safety: Safety::Review,
            what: "Бібліотеки JavaScript-проєкту. Команда npm install завантажить їх знову.",
        },
    },
    NameRule {
        name: ".git",
        class: Class {
            kind: Kind::Documents,
            safety: Safety::Keep,
            what: "Уся історія змін проєкту в Git. Не видаляти, поки проєкт потрібен.",
        },
    },
    NameRule {
        name: "steamapps",
        class: Class {
            kind: Kind::Games,
            safety: Safety::Review,
            what: STEAM,
        },
    },
    NameRule {
        name: "__pycache__",
        class: Class {
            kind: Kind::Cache,
            safety: Safety::Safe,
            what: "Кеш Python. Створюється знову сам.",
        },
    },
];

/// What a file's extension says, lowercase without the dot.
const EXTENSIONS: &[(&[&str], Class)] = &[
    (
        &["mp4", "mkv", "avi", "mov", "webm", "wmv", "m4v", "flv"],
        Class {
            kind: Kind::Video,
            safety: Safety::Review,
            what: "Відео.",
        },
    ),
    (
        &["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus"],
        Class {
            kind: Kind::Music,
            safety: Safety::Review,
            what: "Музика чи інший звук.",
        },
    ),
    (
        &[
            "jpg", "jpeg", "png", "gif", "heic", "webp", "bmp", "tif", "tiff", "psd", "raw", "cr2",
            "nef", "dng",
        ],
        Class {
            kind: Kind::Pictures,
            safety: Safety::Review,
            what: "Фото чи зображення.",
        },
    ),
    (
        &[
            "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "txt",
        ],
        Class {
            kind: Kind::Documents,
            safety: Safety::Review,
            what: "Документ.",
        },
    ),
    (
        &["zip", "rar", "7z", "tar", "gz"],
        Class {
            kind: Kind::Archives,
            safety: Safety::Review,
            what: "Архів. Якщо його вже розпаковано, архів можна прибрати.",
        },
    ),
    (
        &["iso", "img", "vhd", "vhdx"],
        Class {
            kind: Kind::Archives,
            safety: Safety::Review,
            what: "Образ диска. Це може бути й віртуальна машина чи WSL: перевір, перш ніж прибирати.",
        },
    ),
    (
        &["dmp"],
        Class {
            kind: Kind::Temp,
            safety: Safety::Review,
            what: "Знімок пам'яті після збою. Для роботи не потрібен.",
        },
    ),
    (
        &["exe", "msi", "msix"],
        Class {
            kind: Kind::Programs,
            safety: Safety::Unknown,
            what: "Програма чи інсталятор.",
        },
    ),
];

/// `NTUSER.DAT` and its logs: the user's part of the Windows registry.
fn is_hive(name: &str) -> bool {
    name.get(..6)
        .is_some_and(|head| head.eq_ignore_ascii_case("ntuser"))
}

const HIVE: Class = Class {
    kind: Kind::System,
    safety: Safety::Keep,
    what: "Твої налаштування Windows (частина реєстру). Не чіпати.",
};

const INSTALLER: Class = Class {
    kind: Kind::Installers,
    safety: Safety::Review,
    what: "Інсталятор у Завантаженнях. Якщо програму вже встановлено, його можна прибрати.",
};

pub(crate) const UNKNOWN: Class = Class {
    kind: Kind::Other,
    safety: Safety::Unknown,
    what: "Невідомо, що це.",
};

/// What the thing at `path` is: folder names from the drive's top down, ending with its own name.
pub fn classify(path: &[String], is_folder: bool) -> Class {
    let Some(name) = path.last() else {
        return UNKNOWN;
    };
    let place = best_place(path);
    let named = deepest_name(path, is_folder);
    let extension = if is_folder {
        None
    } else {
        extension_class(name)
    };

    // The user's own registry, loose at the top of a profile.
    if !is_folder && path.len() == 3 && path[0].eq_ignore_ascii_case("Users") && is_hive(name) {
        return HIVE;
    }
    // A system place, or one handled as a whole, always wins: `node_modules` inside `Program Files`
    // belongs to a program, and whatever lies in the Recycle Bin goes with the Bin.
    if let Some(rule) = place.filter(|rule| rule.whole || rule.safety == Safety::Keep) {
        return Class {
            kind: rule.kind.unwrap_or(Kind::Other),
            safety: rule.safety,
            what: rule.what,
        };
    }
    // A named folder at or below the place is the more specific answer.
    if let Some((depth, class)) = named
        && place.is_none_or(|rule| depth + 1 >= rule.pattern.len())
    {
        return class;
    }
    match place {
        Some(rule) => match rule.kind {
            Some(kind) => Class {
                kind,
                safety: rule.safety,
                what: rule.what,
            },
            // Only an installer lying straight in Downloads: one in a folder there may be part of
            // something the person keeps.
            None if in_downloads(rule)
                && path.len() == rule.pattern.len() + 1
                && extension.is_some_and(|c| c.kind == Kind::Programs) =>
            {
                INSTALLER
            }
            None => extension.map_or(
                Class {
                    kind: Kind::Personal,
                    safety: rule.safety,
                    what: rule.what,
                },
                |class| Class {
                    safety: rule.safety,
                    what: if rule.own_words {
                        rule.what
                    } else {
                        class.what
                    },
                    ..class
                },
            ),
        },
        None => extension.unwrap_or(UNKNOWN),
    }
}

/// The drive of `root` as `C:`; empty when `root` does not start with a drive letter.
pub fn drive_of(root: &str) -> String {
    match root.as_bytes() {
        [letter, b':', ..] if letter.is_ascii_alphabetic() => root[..2].to_ascii_uppercase(),
        _ => String::new(),
    }
}

/// The folder names of `root` below its drive: `[]` for `C:\\`, `["Users", "artur"]` for `C:\\Users\\artur`.
pub fn below_drive(root: &str) -> Vec<String> {
    let rest = match root.as_bytes() {
        [letter, b':', ..] if letter.is_ascii_alphabetic() => &root[2..],
        _ => root,
    };
    rest.split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

fn in_downloads(rule: &PlaceRule) -> bool {
    rule.pattern.last() == Some(&"Downloads")
}

fn best_place(path: &[String]) -> Option<&'static PlaceRule> {
    PLACES
        .iter()
        .chain(SELF_CLEANED.iter().map(|own| &own.rule))
        .filter(|rule| fits(rule, path))
        // The longest pattern wins; at the same length a rule for the place itself wins.
        .max_by_key(|rule| (rule.pattern.len(), rule.exact))
}

fn fits(rule: &PlaceRule, path: &[String]) -> bool {
    let long_enough = if rule.exact {
        path.len() == rule.pattern.len()
    } else {
        path.len() >= rule.pattern.len()
    };
    long_enough
        && rule
            .pattern
            .iter()
            .zip(path)
            .all(|(want, have)| fits_name(want, have))
}

/// Whether the name `have` is what one part of a pattern wants.
pub(crate) fn fits_name(want: &str, have: &str) -> bool {
    match want.strip_suffix('*') {
        Some(start) => have
            .get(..start.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(start)),
        None => want.eq_ignore_ascii_case(have),
    }
}

/// The deepest folder on the path (or the thing itself, when it is a folder) that a name rule
/// knows, with its depth. Name rules are for folders: a file called `__pycache__` is just a file.
fn deepest_name(path: &[String], is_folder: bool) -> Option<(usize, Class)> {
    let folders = if is_folder {
        path
    } else {
        &path[..path.len().saturating_sub(1)]
    };
    folders
        .iter()
        .enumerate()
        .rev()
        .find_map(|(depth, segment)| {
            NAMES
                .iter()
                .find(|rule| rule.name.eq_ignore_ascii_case(segment))
                .map(|rule| (depth, rule.class))
        })
}

/// Whether the file called `name` only shows something when opened: a video, a sound, a picture or a
/// document, and never a program.
pub fn is_for_looking(name: &str) -> bool {
    extension_class(name).is_some_and(|class| {
        matches!(
            class.kind,
            Kind::Video | Kind::Music | Kind::Pictures | Kind::Documents
        )
    })
}

pub(crate) fn extension_class(name: &str) -> Option<Class> {
    let (_, extension) = name.rsplit_once('.')?;
    EXTENSIONS
        .iter()
        .find(|(list, _)| list.iter().any(|e| e.eq_ignore_ascii_case(extension)))
        .map(|(_, class)| *class)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(path: &str) -> Vec<String> {
        path.split('\\').map(str::to_owned).collect()
    }

    fn file(path: &str) -> Class {
        classify(&at(path), false)
    }

    fn folder(path: &str) -> Class {
        classify(&at(path), true)
    }

    #[test]
    fn programs_are_not_for_looking() {
        for name in ["a.MP4", "Звіт.docx", "b.jpg", "c.flac"] {
            assert!(is_for_looking(name), "{name}");
        }
        for name in ["setup.exe", "a.bat", "a.mp4.lnk", "a.zip", "mp4", "a.js"] {
            assert!(!is_for_looking(name), "{name}");
        }
    }

    #[test]
    fn everything_safe_passes_the_second_wall_and_its_neighbours_do_not() {
        for rule in PLACES.iter().filter(|rule| rule.safety == Safety::Safe) {
            let named: Vec<&str> = rule
                .pattern
                .iter()
                .map(|part| if *part == "*" { "x" } else { part })
                .collect();
            let inside = format!("C:\\{}\\thing", named.join("\\"));
            assert!(!crate::clean::is_protected(&inside), "{inside}");
        }
        for kept in [
            r"C:\Users\a\AppData\Roaming\discord\Local Storage",
            r"C:\Users\a\AppData\Roaming\Code\User\settings.json",
            r"C:\Users\a\AppData\Local\Google\Chrome\User Data\Default\Login Data",
            r"C:\Users\a\AppData\Local\NVIDIA\NvBackend",
            r"C:\Users\a\AppData\Roaming\Adobe\Common\Motion Graphics Templates",
            r"C:\Users\a\AppData\Roaming\npm\node_modules",
            r"C:\Users\a\AppData\Roaming\Telegram Desktop\tdata\key_datas",
            r"C:\Users\a\AppData\Roaming\Telegram Desktop\tdata\user_data",
            r"C:\Users\a\AppData\Local\Spotify\Storage",
            r"C:\Users\a\AppData\Local\CapCut\User Data\Projects",
        ] {
            assert!(crate::clean::is_protected(kept), "{kept}");
            assert_eq!(
                classify(&below_drive(kept), true).safety,
                Safety::Keep,
                "{kept}"
            );
        }
    }

    #[test]
    fn windows_itself_is_kept() {
        assert_eq!(folder("Windows").safety, Safety::Keep);
        assert_eq!(file("Windows\\System32\\kernel32.dll").safety, Safety::Keep);
        assert_eq!(folder("WINDOWS\\winsxs").kind, Kind::System);
        assert_eq!(file("pagefile.sys").safety, Safety::Keep);
        assert_eq!(file("hiberfil.sys").kind, Kind::System);
    }

    #[test]
    fn temporary_files_and_caches_can_go() {
        assert_eq!(file("Windows\\Temp\\x.tmp").safety, Safety::Safe);
        let temp = file("Users\\artur\\AppData\\Local\\Temp\\setup.log");
        assert_eq!((temp.kind, temp.safety), (Kind::Temp, Safety::Safe));
        let chrome =
            folder("Users\\artur\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache");
        assert_eq!((chrome.kind, chrome.safety), (Kind::Cache, Safety::Safe));
        let firefox = file(
            "Users\\a\\AppData\\Local\\Mozilla\\Firefox\\Profiles\\x.default\\cache2\\entries\\1",
        );
        assert_eq!(firefox.safety, Safety::Safe);
        for place in ["Local", "LocalLow"] {
            let shaders = folder(&format!("Users\\a\\AppData\\{place}\\NVIDIA\\DXCache"));
            assert_eq!((shaders.kind, shaders.safety), (Kind::Cache, Safety::Safe));
        }
    }

    #[test]
    fn the_rest_of_app_data_is_kept() {
        assert_eq!(
            folder("Users\\artur\\AppData\\Roaming\\Code").safety,
            Safety::Keep
        );
        // A Chrome profile is not its cache.
        let profile = folder("Users\\a\\AppData\\Local\\Google\\Chrome\\User Data\\Default");
        assert_eq!(profile.safety, Safety::Keep);
    }

    #[test]
    fn a_profile_is_kept_whole_but_its_contents_are_judged() {
        assert_eq!(folder("Users").safety, Safety::Keep);
        assert_eq!(folder("Users\\artur").safety, Safety::Keep);
        let video = file("Users\\artur\\Videos\\trip.MP4");
        assert_eq!((video.kind, video.safety), (Kind::Video, Safety::Review));
        let unknown = folder("Users\\artur\\Projects");
        assert_eq!(unknown.safety, Safety::Unknown);
    }

    #[test]
    fn installers_in_downloads_are_named_so() {
        assert_eq!(file("Users\\artur\\Downloads\\setup.exe"), INSTALLER);
        assert_ne!(file("Users\\artur\\Downloads\\tools\\setup.exe"), INSTALLER);
        assert_ne!(file("Users\\artur\\code\\__pycache__").safety, Safety::Safe);
        let zip = file("Users\\artur\\Downloads\\photos.zip");
        assert_eq!((zip.kind, zip.safety), (Kind::Archives, Safety::Review));
        let other = file("Users\\artur\\Downloads\\notes.xyz");
        assert_eq!((other.kind, other.safety), (Kind::Personal, Safety::Review));
        // A program elsewhere is not an installer.
        assert_eq!(file("Tools\\app.exe").kind, Kind::Programs);
        assert_eq!(file("Tools\\app.exe").safety, Safety::Unknown);
    }

    #[test]
    fn programs_are_kept_and_games_go_through_their_launcher() {
        assert_eq!(
            folder("Program Files\\Mozilla Firefox").safety,
            Safety::Keep
        );
        let steam = folder("Program Files (x86)\\Steam\\steamapps\\common\\Portal 2");
        assert_eq!((steam.kind, steam.safety), (Kind::Games, Safety::Review));
        // A Steam library on another drive.
        let library = folder("SteamLibrary\\steamapps\\common\\Dota 2");
        assert_eq!(library.kind, Kind::Games);
    }

    #[test]
    fn named_folders_count_anywhere_but_not_inside_system_places() {
        let modules = folder("Users\\artur\\Documents\\site\\node_modules");
        assert_eq!(
            (modules.kind, modules.safety),
            (Kind::Cache, Safety::Review)
        );
        let inside = file("Users\\artur\\Documents\\site\\node_modules\\react\\index.js");
        assert_eq!(inside.kind, Kind::Cache);
        assert_eq!(folder("Projects\\app\\.git").safety, Safety::Keep);
        // Inside Program Files the program owns it.
        let shipped = folder("Program Files\\Editor\\resources\\node_modules");
        assert_eq!(
            (shipped.kind, shipped.safety),
            (Kind::Programs, Safety::Keep)
        );
    }

    #[test]
    fn knows_a_scanned_folder_below_its_drive() {
        assert!(below_drive("C:\\").is_empty());
        assert_eq!(below_drive("C:\\Users\\artur\\"), ["Users", "artur"]);
        assert_eq!(below_drive("D:"), Vec::<String>::new());
        assert_eq!(drive_of("c:\\Users"), "C:");
        assert_eq!(drive_of("\\\\server\\share"), "");
    }

    #[test]
    fn temp_folders_stay_while_their_contents_can_go() {
        assert_eq!(folder("Windows\\Temp").safety, Safety::Review);
        assert_eq!(file("Windows\\Temp\\x.tmp").safety, Safety::Safe);
        assert_eq!(
            folder("Users\\a\\AppData\\Local\\Temp").safety,
            Safety::Review
        );
        assert_eq!(
            folder("Users\\a\\AppData\\Local\\Temp\\sub").safety,
            Safety::Safe
        );
    }

    #[test]
    fn what_goes_as_a_whole_is_not_judged_inside() {
        let binned = folder("$Recycle.Bin\\S-1-5-21\\$R1AB2C3\\__pycache__");
        assert_eq!((binned.kind, binned.safety), (Kind::Temp, Safety::Review));
        let old = file("Windows.old\\Users\\a\\AppData\\Local\\Temp\\x.log");
        assert_eq!(old.safety, Safety::Review);
        assert_eq!(folder("$SysReset").safety, Safety::Review);
    }

    #[test]
    fn the_top_of_the_drive_and_the_registry_are_kept() {
        assert_eq!(file("bootmgr").safety, Safety::Keep);
        assert_eq!(folder("Boot").safety, Safety::Keep);
        assert_eq!(folder("Config.Msi").safety, Safety::Keep);
        assert_eq!(file("Users\\artur\\NTUSER.DAT"), HIVE);
        assert_eq!(file("Users\\artur\\ntuser.dat.LOG1"), HIVE);
        // Only at the top of the profile.
        assert_eq!(
            file("Users\\artur\\Documents\\ntuser-notes.txt").kind,
            Kind::Documents
        );
    }

    #[test]
    fn onedrive_keeps_its_warning_for_every_file() {
        let photo = file("Users\\a\\OneDrive\\Photos\\a.jpg");
        assert_eq!((photo.kind, photo.safety), (Kind::Pictures, Safety::Review));
        assert!(photo.what.contains("хмарі"));
        let work = file("Users\\a\\OneDrive - Contoso\\report.docx");
        assert!(work.what.contains("хмарі"));
        // Steam installed under the 64-bit Program Files too.
        assert_eq!(
            folder("Program Files\\Steam\\steamapps\\common\\X").kind,
            Kind::Games
        );
    }

    #[test]
    fn unknown_is_said_plainly() {
        assert_eq!(folder("Data"), UNKNOWN);
        assert_eq!(file("Data\\readme"), UNKNOWN);
        assert_eq!(classify(&[], true), UNKNOWN);
    }

    #[test]
    fn every_explanation_is_a_sentence() {
        let all = PLACES
            .iter()
            .map(|r| r.what)
            .chain(NAMES.iter().map(|r| r.class.what))
            .chain(EXTENSIONS.iter().map(|(_, c)| c.what))
            .chain([INSTALLER.what, UNKNOWN.what, HIVE.what]);
        for what in all {
            assert!(what.ends_with('.'), "{what}");
        }
    }

    #[test]
    fn serializes_for_the_window() {
        let json = serde_json::to_value(file("pagefile.sys")).expect("serializes");
        assert_eq!(json["kind"], "system");
        assert_eq!(json["safety"], "keep");
    }
}
