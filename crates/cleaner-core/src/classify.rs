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
/// one name (a user's own folder), compared without regard to case as Windows does.
struct PlaceRule {
    pattern: &'static [&'static str],
    /// Only the place itself, not what lies inside it.
    exact: bool,
    /// `None`: the place says how safe it is, the file's extension says what it is.
    kind: Option<Kind>,
    safety: Safety,
    what: &'static str,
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
    }
}

const fn personal(pattern: &'static [&'static str], what: &'static str) -> PlaceRule {
    PlaceRule {
        pattern,
        exact: false,
        kind: None,
        safety: Safety::Review,
        what,
    }
}

const BROWSER_CACHE: &str = "Кеш браузера: збережені сторінки, щоб відкривати їх швидше. Можна прибрати, браузер завантажить знову.";
const STEAM: &str = "Гра зі Steam. Видаляй її через сам Steam.";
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
    place(
        &["Windows", "SoftwareDistribution", "Download"],
        Kind::Temp,
        Safety::Review,
        "Завантажені оновлення Windows. Прибирає їх сама Windows.",
    ),
    place(
        &["Windows.old"],
        Kind::System,
        Safety::Review,
        "Попередня Windows після оновлення. Прибирається в Параметрах → Система → Сховище.",
    ),
    place(
        &["$Windows.~BT"],
        Kind::Temp,
        Safety::Review,
        "Залишки оновлення Windows. Прибирає їх сама Windows.",
    ),
    place(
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
        &["ProgramData"],
        Kind::Programs,
        Safety::Keep,
        "Дані програм для всіх користувачів комп'ютера.",
    ),
    place(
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
    only(
        &["hiberfil.sys"],
        Kind::System,
        Safety::Keep,
        "Файл сну (гібернації). Вимикається в налаштуваннях живлення, вручну не видаляти.",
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
        "Тимчасові файли програм. Можна прибрати, зайняті Windows сама пропустить.",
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
            "Google",
            "Chrome",
            "User Data",
            "*",
            "Cache",
        ],
        Kind::Cache,
        Safety::Safe,
        BROWSER_CACHE,
    ),
    place(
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
        Kind::Cache,
        Safety::Safe,
        BROWSER_CACHE,
    ),
    place(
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
        Kind::Cache,
        Safety::Safe,
        BROWSER_CACHE,
    ),
    place(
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
        Kind::Cache,
        Safety::Safe,
        BROWSER_CACHE,
    ),
    place(
        &[
            "Users", "*", "AppData", "Local", "Mozilla", "Firefox", "Profiles", "*", "cache2",
        ],
        Kind::Cache,
        Safety::Safe,
        BROWSER_CACHE,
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
    personal(
        &["Users", "*", "OneDrive"],
        "Твої файли в OneDrive. Видалене тут зникне і в хмарі.",
    ),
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

const INSTALLER: Class = Class {
    kind: Kind::Installers,
    safety: Safety::Review,
    what: "Інсталятор у Завантаженнях. Якщо програму вже встановлено, його можна прибрати.",
};

const UNKNOWN: Class = Class {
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
    let named = deepest_name(path);
    let extension = if is_folder {
        None
    } else {
        extension_class(name)
    };

    // A system place always wins: `node_modules` inside `Program Files` belongs to a program.
    let keep_place = place.filter(|rule| rule.safety == Safety::Keep);
    if let Some(rule) = keep_place {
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
            None if in_downloads(rule) && extension.is_some_and(|c| c.kind == Kind::Programs) => {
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
                    ..class
                },
            ),
        },
        None => extension.unwrap_or(UNKNOWN),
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
        .filter(|rule| fits(rule, path))
        .max_by_key(|rule| rule.pattern.len())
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
            .all(|(want, have)| *want == "*" || want.eq_ignore_ascii_case(have))
}

/// The deepest folder on the path (or the thing itself) that a name rule knows, with its depth.
fn deepest_name(path: &[String]) -> Option<(usize, Class)> {
    path.iter().enumerate().rev().find_map(|(depth, segment)| {
        NAMES
            .iter()
            .find(|rule| rule.name.eq_ignore_ascii_case(segment))
            .map(|rule| (depth, rule.class))
    })
}

fn extension_class(name: &str) -> Option<Class> {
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
    fn windows_itself_is_kept() {
        assert_eq!(folder("Windows").safety, Safety::Keep);
        assert_eq!(file("Windows\\System32\\kernel32.dll").safety, Safety::Keep);
        assert_eq!(folder("WINDOWS\\winsxs").kind, Kind::System);
        assert_eq!(file("pagefile.sys").safety, Safety::Keep);
        assert_eq!(file("hiberfil.sys").kind, Kind::System);
    }

    #[test]
    fn temporary_files_and_caches_can_go() {
        assert_eq!(folder("Windows\\Temp").safety, Safety::Safe);
        let temp = file("Users\\artur\\AppData\\Local\\Temp\\setup.log");
        assert_eq!((temp.kind, temp.safety), (Kind::Temp, Safety::Safe));
        let chrome =
            folder("Users\\artur\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache");
        assert_eq!((chrome.kind, chrome.safety), (Kind::Cache, Safety::Safe));
        let firefox = file(
            "Users\\a\\AppData\\Local\\Mozilla\\Firefox\\Profiles\\x.default\\cache2\\entries\\1",
        );
        assert_eq!(firefox.safety, Safety::Safe);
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
            .chain([INSTALLER.what, UNKNOWN.what]);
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
