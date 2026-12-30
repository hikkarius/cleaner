//! A guess at what an unknown thing is, from its name, its contents and what lies next to it. It says
//! "схоже" (seems) every time and never changes how safe the thing is: that stays unknown.

use crate::classify::{Class, Kind, UNKNOWN, extension_class};
use crate::pick::looks_like_program;
use crate::scan::FolderNode;

const MODEL: &str =
    "Схоже, це модель для ШІ: її завантажила програма, що розпізнає мовлення, текст чи картинки.";
const PROGRAM_DATA: &str = "Схоже, це дані якоїсь програми чи гри.";
const NEXT_TO_PROGRAM: &str = "Схоже, це дані програми, яка лежить поруч.";
const HOLDS_PROGRAM: &str = "Схоже, це папка програми.";

/// Folders where programs keep the models they download.
const OF_MODELS: &[&str] = &["huggingface", "whisper", "ollama", ".lmstudio", "torch"];

/// What an extension that `classify` does not know hints at, lowercase without the dot.
const HINTS: &[(&[&str], &str)] = &[
    (&["gguf", "safetensors", "onnx", "pt", "pth", "ckpt"], MODEL),
    (
        &["vmdk", "vdi", "qcow2"],
        "Схоже, це диск віртуальної машини.",
    ),
    (
        &["db", "sqlite", "sqlite3", "mdb"],
        "Схоже, це база даних якоїсь програми.",
    ),
    (&["log", "etl"], "Схоже, це журнал роботи програми."),
    (&["bak", "old"], "Схоже, це резервна копія."),
    (
        &["tmp", "part", "crdownload"],
        "Схоже, це тимчасовий або недокачаний файл.",
    ),
    (
        &["prproj", "aep", "drp", "veg"],
        "Схоже, це проєкт монтажу відео.",
    ),
    (
        &["py", "js", "ts", "rs", "json", "xml", "yml", "yaml", "ini"],
        "Схоже, це код або налаштування.",
    ),
    (&["pak", "vpk", "dat", "bin", "cab", "dll"], PROGRAM_DATA),
];

/// `class` with a guess instead of "unknown", if there is one. `path` leads from the drive to the thing,
/// `folder` is its contents when it is a folder, `parent` the folder it lies in.
pub(crate) fn guess(
    class: Class,
    path: &[String],
    folder: Option<&FolderNode>,
    parent: Option<&FolderNode>,
) -> Class {
    if class != UNKNOWN {
        return class;
    }
    let of_models = path
        .iter()
        .any(|part| OF_MODELS.iter().any(|name| part.eq_ignore_ascii_case(name)));
    let what = if of_models {
        Some(MODEL)
    } else if let Some(folder) = folder {
        of_folder(folder)
    } else {
        path.last().and_then(|name| of_extension(name)).or_else(|| {
            parent
                .is_some_and(looks_like_program)
                .then_some(NEXT_TO_PROGRAM)
        })
    };
    Class {
        what: what.unwrap_or(class.what),
        ..class
    }
}

fn of_extension(name: &str) -> Option<&'static str> {
    let (_, end) = name.rsplit_once('.')?;
    HINTS
        .iter()
        .find(|(ends, _)| ends.iter().any(|e| end.eq_ignore_ascii_case(e)))
        .map(|(_, what)| *what)
}

/// What takes most of the folder.
fn of_folder(folder: &FolderNode) -> Option<&'static str> {
    if looks_like_program(folder) {
        return Some(HOLDS_PROGRAM);
    }
    const KINDS: [(Kind, &str); 6] = [
        (Kind::Video, "Схоже, тут переважно відео."),
        (Kind::Music, "Схоже, тут переважно музика чи інший звук."),
        (Kind::Pictures, "Схоже, тут переважно фото й зображення."),
        (Kind::Documents, "Схоже, тут переважно документи."),
        (
            Kind::Archives,
            "Схоже, тут переважно архіви й образи дисків.",
        ),
        (
            Kind::Programs,
            "Схоже, тут переважно програми чи інсталятори.",
        ),
    ];
    let mut sums = [0u64; KINDS.len()];
    let mut stack = vec![folder];
    while let Some(next) = stack.pop() {
        for file in &next.files {
            let kind = extension_class(&file.name).map(|class| class.kind);
            if let Some(index) = KINDS.iter().position(|(k, _)| Some(*k) == kind) {
                sums[index] += file.bytes;
            }
        }
        stack.extend(&next.folders);
    }
    let (index, most) = sums.into_iter().enumerate().max_by_key(|(_, sum)| *sum)?;
    (most > 0 && most * 5 >= folder.bytes * 3).then_some(KINDS[index].1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::{Safety, classify};
    use crate::scan::find_folder;
    use crate::scan::tests::tree_of;

    fn said(files: &[&str], path: &str, is_folder: bool) -> Class {
        let tree = tree_of(files);
        let path: Vec<String> = path.split('\\').map(str::to_owned).collect();
        let folder = is_folder.then(|| find_folder(&tree, &path).expect("the folder"));
        let parent = find_folder(&tree, &path[..path.len() - 1]);
        guess(classify(&path, is_folder), &path, folder, parent)
    }

    #[test]
    fn a_file_is_guessed_by_its_ending_its_folder_and_its_neighbours() {
        let file = |path: &str| said(&[&format!(r"D:\{path}")], path, false).what;
        assert_eq!(file(r"stuff\large-v3.SAFETENSORS"), MODEL);
        assert_eq!(file(r"huggingface\hub\blobs\0a1b"), MODEL);
        assert_eq!(
            file(r"stuff\base.sqlite"),
            "Схоже, це база даних якоїсь програми."
        );
        assert_eq!(file(r"stuff\readme"), UNKNOWN.what);
        let near = [r"D:\App\app.exe", r"D:\App\lib.dll", r"D:\App\content"];
        assert_eq!(said(&near, r"App\content", false).what, NEXT_TO_PROGRAM);
    }

    #[test]
    fn a_folder_is_guessed_by_what_takes_most_of_it() {
        let films = [r"D:\x\a.mp4", r"D:\x\deep\b.mkv", r"D:\x\c.zzz"];
        let class = said(&films, "x", true);
        assert_eq!(class.what, "Схоже, тут переважно відео.");
        assert_eq!(class.safety, Safety::Unknown);
        let mixed = [r"D:\x\a.mp4", r"D:\x\b.pdf", r"D:\x\c.zzz"];
        assert_eq!(said(&mixed, "x", true).what, UNKNOWN.what);
        let app = [r"D:\x\a.exe", r"D:\x\a.dll", r"D:\x\film.mp4"];
        assert_eq!(said(&app, "x", true).what, HOLDS_PROGRAM);
    }

    #[test]
    fn what_is_known_is_not_guessed() {
        let path = r"Users\a\Videos\film.mp4";
        assert_eq!(said(&[&format!(r"C:\{path}")], path, false).what, "Відео.");
    }

    #[test]
    fn every_guess_says_that_it_is_one() {
        for (_, what) in HINTS {
            assert!(what.starts_with("Схоже, ") && what.ends_with('.'), "{what}");
        }
    }
}
