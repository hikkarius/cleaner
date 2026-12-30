//! Cleaning: what can go, and sending it to the Recycle Bin. Never anything else.
//!
//! A plan is built from the last scan's tree and the rules of [`crate::classify`]: temporary files,
//! caches, and (only when the person picks them) old installers in Downloads. The window shows the
//! plan and asks; only then [`recycle`] runs, and it checks every path again first: it must still
//! exist, not be a link or junction, still be in the same group, not be a protected place, lie on a
//! fixed drive, and for temporary files still be older than a week. What passes goes to the Recycle
//! Bin, so all of it can be put back.

use crate::classify::{
    Class, Kind, SELF_CLEANED, Safety, below_drive, classify, drive_of, fits_name,
};
use crate::history::Gone;
use crate::scan::{FolderNode, Place};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A group on the "can be cleaned" screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    /// Temporary files and crash reports, older than a week.
    Temp,
    /// Browser caches and the like, which programs make again.
    Caches,
    /// Installers in Downloads: only the person knows whether they are still wanted.
    Installers,
}

/// Temporary files younger than this are left alone: an installer may still need them after a restart.
const TEMP_MIN_AGE: u64 = 7 * 24 * 60 * 60;

impl Group {
    /// The group a thing belongs to, if it can be cleaned at all.
    fn of(class: Class) -> Option<Group> {
        match (class.safety, class.kind) {
            (Safety::Safe, Kind::Temp) => Some(Group::Temp),
            (Safety::Safe, Kind::Cache) => Some(Group::Caches),
            (Safety::Review, Kind::Installers) => Some(Group::Installers),
            _ => None,
        }
    }

    /// Whether the screen ticks the group by itself; the person always confirms.
    pub fn on_by_default(self) -> bool {
        self != Group::Installers
    }

    fn min_age(self) -> u64 {
        match self {
            Group::Temp => TEMP_MIN_AGE,
            Group::Caches | Group::Installers => 0,
        }
    }
}

/// One thing the plan offers to clean: a file or a whole folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Candidate {
    /// Its number in the plan; the window sends these back.
    pub id: usize,
    pub group: Group,
    /// The full Windows path, `C:\Users\…`.
    pub path: String,
    pub is_folder: bool,
    pub bytes: u64,
    /// The newest change inside it (for a file, its own), seconds since 1970.
    pub newest: Option<u64>,
}

/// A group as the screen shows it: its words, its total, every id in it and its biggest items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupView {
    pub group: Group,
    pub title: &'static str,
    pub what: &'static str,
    pub on_by_default: bool,
    pub bytes: u64,
    /// Every candidate of the group, so ticking the group takes all of them.
    pub ids: Vec<usize>,
    /// The biggest ones, for the list on screen.
    pub items: Vec<Candidate>,
}

impl Group {
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Group::Temp => (
                "Тимчасові файли",
                "Тимчасові файли Windows і програм, старші за тиждень, і звіти про збої. Свіжіші лишаються: їх ще може чекати інсталятор.",
            ),
            Group::Caches => (
                "Кеші",
                "Кеші браузерів, ігор, Discord, VS Code, Adobe та інших програм. Вони створять їх знову, перший запуск буде трохи повільнішим.",
            ),
            Group::Installers => (
                "Інсталятори в Завантаженнях",
                "Якщо програму вже встановлено, її інсталятор можна прибрати. Познач лише ті, що точно не потрібні.",
            ),
        }
    }
}

/// The clean-up screen's offer: its groups, and the generation of the plan that the window sends
/// back with its choice, so a choice made before a new scan is never applied to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CleanupOffer {
    pub generation: u64,
    pub groups: Vec<GroupView>,
    /// Caches the program only tells about: their own programs empty them.
    pub elsewhere: Vec<Elsewhere>,
}

/// A cache that its own program empties, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Elsewhere {
    pub title: &'static str,
    pub how: &'static str,
    pub bytes: u64,
}

/// Less than this is not worth opening another program for.
const WORTH_A_VISIT: u64 = 50 * 1024 * 1024;

/// The caches in the person's profile that only their own programs should empty, biggest first.
pub fn elsewhere(tree: &FolderNode, base: &Place) -> Vec<Elsewhere> {
    let mut found: Vec<Elsewhere> = Vec::new();
    for own in SELF_CLEANED {
        let mut path = base.below.to_vec();
        let bytes = bytes_at(tree, base, own.pattern(), &mut path);
        match found.iter_mut().find(|e| e.title == own.title) {
            Some(same) => same.bytes += bytes,
            None => found.push(Elsewhere {
                title: own.title,
                how: own.how(),
                bytes,
            }),
        }
    }
    found.retain(|e| e.bytes >= WORTH_A_VISIT);
    found.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    found
}

/// How much lies in `folder`, at `path`, where `pattern` points to.
fn bytes_at(folder: &FolderNode, at: &Place, pattern: &[&str], path: &mut Vec<String>) -> u64 {
    let on_the_way = path.len() < pattern.len()
        && pattern
            .iter()
            .zip(&*path)
            .all(|(want, have)| fits_name(want, have));
    if !on_the_way || !own_place(at.drive, path, at.profile) {
        return 0;
    }
    let want = pattern[path.len()];
    let last = path.len() + 1 == pattern.len();
    let mut bytes = 0;
    if last {
        let files = folder.files.iter().filter(|f| fits_name(want, &f.name));
        bytes += files.map(|f| f.bytes).sum::<u64>();
    }
    for sub in folder.folders.iter().filter(|f| fits_name(want, &f.name)) {
        if last {
            bytes += sub.bytes;
        } else {
            path.push(sub.name.clone());
            bytes += bytes_at(sub, at, pattern, path);
            path.pop();
        }
    }
    bytes
}

/// The plan grouped for the screen, groups in a fixed order, each with up to `shown` biggest items.
pub fn summarize(plan: &[Candidate], shown: usize) -> Vec<GroupView> {
    [Group::Temp, Group::Caches, Group::Installers]
        .into_iter()
        .filter_map(|group| {
            let mut members: Vec<&Candidate> = plan.iter().filter(|c| c.group == group).collect();
            if members.is_empty() {
                return None;
            }
            members.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
            let (title, what) = group.words();
            Some(GroupView {
                group,
                title,
                what,
                on_by_default: group.on_by_default(),
                bytes: members.iter().map(|c| c.bytes).sum(),
                ids: members.iter().map(|c| c.id).collect(),
                // Installers are the person's choice, so every one of them is listed.
                items: members
                    .iter()
                    .take(if group == Group::Installers {
                        usize::MAX
                    } else {
                        shown
                    })
                    .map(|c| (*c).clone())
                    .collect(),
            })
        })
        .collect()
}

/// What can be cleaned under `tree`; `base` says where the tree lies. Other people's profiles, and
/// profiles on other drives (an old Windows on a second disk), are never offered, and without
/// `base.profile` no profile is. `now` is in seconds since 1970.
pub fn plan(tree: &FolderNode, base: &Place, now: u64) -> Vec<Candidate> {
    let mut found = Vec::new();
    let mut path = base.below.to_vec();
    walk(tree, base, now, &mut path, &mut found);
    for (id, candidate) in found.iter_mut().enumerate() {
        candidate.id = id;
    }
    found
}

/// Whether a program that Windows knows runs from the thing at `path` (one started from Temp, one kept
/// loose in Downloads). In `AppData` a cache may well lie in its program's folder, so there only what
/// is in the cache counts.
fn runs_from(at: &Place, path: &str, group: Group) -> bool {
    let in_appdata = below_drive(path)
        .get(2)
        .is_some_and(|name| name.eq_ignore_ascii_case("AppData"));
    let own_cache = group == Group::Caches && in_appdata;
    at.in_use.holds_program(path) || (!own_cache && at.in_use.is_program(path))
}

fn walk(
    folder: &FolderNode,
    at: &Place,
    now: u64,
    path: &mut Vec<String>,
    found: &mut Vec<Candidate>,
) {
    if !own_place(at.drive, path, at.profile) {
        return;
    }
    // Files are judged only where the folder can hold something to clean: in temporary and cache
    // places and in personal folders such as Downloads. Elsewhere (Windows, programs) never.
    let here = classify(path, true);
    let files_matter = matches!(here.kind, Kind::Temp | Kind::Cache | Kind::Personal);
    if files_matter && !path.is_empty() {
        for file in &folder.files {
            path.push(file.name.clone());
            if let Some(group) = Group::of(classify(path, false))
                && !is_protected(&full_path(at.drive, path))
                && !runs_from(at, &full_path(at.drive, path), group)
                && old_enough(group, file.modified, now)
                && file.bytes > 0
            {
                found.push(candidate(
                    at.drive,
                    path,
                    group,
                    false,
                    file.bytes,
                    file.modified,
                ));
            }
            path.pop();
        }
    }
    for sub in &folder.folders {
        path.push(sub.name.clone());
        match Group::of(classify(path, true)) {
            // A folder that can go goes whole or not at all: a fresh one may be an install at work,
            // so nothing inside it is offered either.
            Some(group) => {
                let newest = newest_change(sub);
                if !sub.unreadable
                    && sub.bytes > 0
                    && !is_protected(&full_path(at.drive, path))
                    && !runs_from(at, &full_path(at.drive, path), group)
                    && old_enough(group, newest, now)
                {
                    found.push(candidate(at.drive, path, group, true, sub.bytes, newest));
                }
            }
            None => walk(sub, at, now, path, found),
        }
        path.pop();
    }
}

/// Whether `path` (folder names below `drive`, `C:`) lies outside every profile but `profile`
/// (`C:\Users\artur`), the person's own.
pub(crate) fn own_place(drive: &str, path: &[String], profile: Option<&str>) -> bool {
    match path {
        [users, name, ..] if users.eq_ignore_ascii_case("Users") => profile.is_some_and(|own| {
            let below = below_drive(own);
            drive_of(own).eq_ignore_ascii_case(drive)
                && below.len() == 2
                && below[0].eq_ignore_ascii_case("Users")
                && below[1].to_lowercase() == name.to_lowercase()
        }),
        _ => true,
    }
}

fn candidate(
    drive: &str,
    path: &[String],
    group: Group,
    is_folder: bool,
    bytes: u64,
    newest: Option<u64>,
) -> Candidate {
    Candidate {
        id: 0,
        group,
        path: full_path(drive, path),
        is_folder,
        bytes,
        newest,
    }
}

fn full_path(drive: &str, path: &[String]) -> String {
    let mut full = drive.to_owned();
    for part in path {
        full.push('\\');
        full.push_str(part);
    }
    full
}

/// Old enough for its group. A temporary item whose age is unknown is left alone.
fn old_enough(group: Group, newest: Option<u64>, now: u64) -> bool {
    match group.min_age() {
        0 => true,
        age => newest.is_some_and(|at| now.saturating_sub(at) >= age),
    }
}

/// The newest change of any file under `folder`; `None` when anything inside is of unknown age or
/// could not be read, so such a folder is never taken for old.
fn newest_change(folder: &FolderNode) -> Option<u64> {
    if folder.unreadable {
        return None;
    }
    let mut newest = 0;
    for file in &folder.files {
        newest = newest.max(file.modified?);
    }
    for sub in &folder.folders {
        newest = newest.max(newest_change(sub)?);
    }
    Some(newest)
}

/// Places that can never be cleaned, whatever any rule says, with everything inside them. A second
/// wall behind [`classify`], so one wrong rule there cannot reach Windows, programs or documents:
/// of `Windows` only what is in its `Temp` passes, of `AppData` only what is in the temporary folder
/// or in a folder named as a cache, and of a person's own folders only Downloads.
pub fn is_protected(path: &str) -> bool {
    const WHOLE: &[&str] = &[
        "Program Files",
        "Program Files (x86)",
        "ProgramData",
        "System Volume Information",
        "$Recycle.Bin",
        "Recovery",
        "Boot",
        "EFI",
        "pagefile.sys",
        "hiberfil.sys",
        "swapfile.sys",
    ];
    const OWN: &[&str] = &["Desktop", "Documents", "Pictures", "Videos", "Music"];
    /// Folders in `AppData` that may go, themselves or by parts.
    const CACHES: &[&str] = &[
        "Cache",
        "Code Cache",
        "GPUCache",
        "CachedData",
        "cache2",
        "CrashDumps",
        "ReportArchive",
        "ReportQueue",
        "D3DSCache",
        "DXCache",
        "DxcCache",
        "GLCache",
        "npm-cache",
        "v3-cache",
        "Media Cache",
        "Media Cache Files",
        "media_cache",
    ];
    let below = below_drive(path);
    let is = |index: usize, names: &[&str]| {
        below
            .get(index)
            .is_some_and(|part| names.iter().any(|n| n.eq_ignore_ascii_case(part)))
    };
    if below.is_empty() || is(0, WHOLE) {
        return true;
    }
    if is(0, &["Windows"]) {
        return !(is(1, &["Temp"]) && below.len() > 2);
    }
    if !is(0, &["Users"]) {
        return false;
    }
    if below.len() <= 3 || is(2, OWN) || below[2].to_lowercase().starts_with("onedrive") {
        return true;
    }
    if is(2, &["AppData"]) {
        let temporary = is(3, &["Local"]) && is(4, &["Temp"]) && below.len() > 5;
        let cache = (4..below.len()).any(|index| is(index, CACHES));
        return !(temporary || cache);
    }
    false
}

/// Why a thing was left where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// It is gone, or changed since the scan.
    Changed,
    /// Open in a program now, or Windows does not let it be read or moved.
    Busy,
    /// Windows could only delete it for good: too big for the Recycle Bin, or there is none.
    NoRoom,
    /// The folder holds too many files to check them all again.
    TooMany,
    /// It is, holds or lies behind a link to another place.
    Link,
    /// The rules do not allow it.
    NotAllowed,
    /// No other copy of the file would stay.
    LastCopy,
    /// It is personal, so it goes only by itself, after the person has looked through it.
    Personal,
}

impl Why {
    /// Its name for the window, as in JSON.
    pub fn code(self) -> &'static str {
        match self {
            Why::Changed => "changed",
            Why::Busy => "busy",
            Why::NoRoom => "no_room",
            Why::TooMany => "too_many",
            Why::Link => "link",
            Why::NotAllowed => "not_allowed",
            Why::LastCopy => "last_copy",
            Why::Personal => "personal",
        }
    }
}

/// One thing that was left where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Left {
    pub path: String,
    /// Its group on the "can be cleaned" screen; none for a copy of a file or a thing picked by hand.
    pub group: Option<Group>,
    pub bytes: u64,
    pub why: Why,
}

/// What came of a clean-up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Outcome {
    /// Things now in the Recycle Bin.
    pub recycled: u64,
    pub recycled_bytes: u64,
    /// The same things by name, for the history; the window does not need them.
    #[serde(skip)]
    pub gone: Vec<Gone>,
    /// Its time in the history, by which it can be put back; set once it is written down.
    pub at: Option<u64>,
    /// Things left where they are, and why.
    pub left: Vec<Left>,
    /// Things never tried, because the person stopped the clean-up.
    pub not_reached: u64,
}

/// How the second check sees the computer.
pub struct Checks<'a> {
    /// Whether a drive root (`C:\`) is a fixed disk of its own (not a subst of a folder).
    pub on_fixed_drive: &'a dyn Fn(&str) -> bool,
    /// The person's own folder, `C:\Users\artur`, as for [`plan`].
    pub profile: Option<&'a str>,
}

/// Sends the `chosen` candidates to the Recycle Bin one at a time, each checked again first. `send`
/// puts one path in the Recycle Bin (on Windows, [`to_recycle_bin`], which never deletes for good).
/// `go_on` hears before each one how many are done, and stops the clean-up by saying `false`; what
/// is already in the Recycle Bin stays there. `now` is in seconds since 1970.
pub fn recycle(
    chosen: &[&Candidate],
    now: u64,
    checks: &Checks,
    send: impl FnMut(&Path) -> Result<(), Why>,
    go_on: impl FnMut(usize) -> bool,
) -> Outcome {
    recycle_at(
        chosen,
        now,
        checks,
        &|path| PathBuf::from(path),
        send,
        go_on,
    )
}

/// [`recycle`], with `place` turning a Windows path into its place on this disk. In the program the
/// two are the same; tests map `C:\…` onto folders they made.
fn recycle_at(
    chosen: &[&Candidate],
    now: u64,
    checks: &Checks,
    place: &dyn Fn(&str) -> PathBuf,
    mut send: impl FnMut(&Path) -> Result<(), Why>,
    mut go_on: impl FnMut(usize) -> bool,
) -> Outcome {
    let mut outcome = Outcome::default();
    let mut seen = std::collections::HashSet::new();
    for (done, candidate) in chosen.iter().enumerate() {
        if !go_on(done) {
            outcome.not_reached = (chosen.len() - done) as u64;
            break;
        }
        // The same thing asked twice goes once.
        if !seen.insert(candidate.path.to_lowercase()) {
            continue;
        }
        let sent =
            still_fine(candidate, now, checks, place).and_then(|()| send(&place(&candidate.path)));
        match sent {
            Ok(()) => {
                outcome.recycled += 1;
                outcome.recycled_bytes += candidate.bytes;
                outcome.gone.push(Gone {
                    path: candidate.path.clone(),
                    bytes: candidate.bytes,
                });
            }
            Err(why) => outcome.left.push(Left {
                path: candidate.path.clone(),
                group: Some(candidate.group),
                bytes: candidate.bytes,
                why,
            }),
        }
    }
    outcome
}

/// The most entries a folder may hold for the check below; a bigger one is left for another time.
const DEEP_CHECK_LIMIT: usize = 100_000;

/// The second check, just before the Recycle Bin: the Windows path must still be allowed, the thing
/// must still be what the plan saw, and for temporary files nothing inside may be newer than a week
/// (by change or by creation, as copies keep old change dates).
fn still_fine(
    candidate: &Candidate,
    now: u64,
    checks: &Checks,
    place: &dyn Fn(&str) -> PathBuf,
) -> Result<(), Why> {
    let class = classify(&below_drive(&candidate.path), candidate.is_folder);
    if is_protected(&candidate.path) || Group::of(class) != Some(candidate.group) {
        return Err(Why::NotAllowed);
    }
    let newest = still_there(&candidate.path, candidate.is_folder, checks, place)?;
    if old_enough(candidate.group, Some(newest), now) {
        Ok(())
    } else {
        Err(Why::Changed)
    }
}

/// The part of the second check that holds for anything that goes: a plain path on a fixed drive, no
/// other person's, every folder on the way still a real folder, and the thing itself still a file or
/// a folder as before. A folder is walked again: no links inside, all readable. Says when anything in
/// it last changed or was made, seconds since 1970.
pub(crate) fn still_there(
    path: &str,
    is_folder: bool,
    checks: &Checks,
    place: &dyn Fn(&str) -> PathBuf,
) -> Result<u64, Why> {
    let Some(drive) = path.get(..3) else {
        return Err(Why::NotAllowed);
    };
    let lettered = drive.as_bytes()[0].is_ascii_alphabetic() && drive.ends_with(":\\");
    let below = below_drive(path);
    // Windows drops trailing dots and spaces and resolves `.` and `..`, so the rules could judge
    // one path while Windows deletes another. Such names never come from a scan.
    let plain = !below.is_empty()
        && below.iter().all(|part| {
            part != "." && part != ".." && !part.ends_with('.') && !part.ends_with(' ')
        })
        && !path.contains('/');
    if !lettered || !plain || !(checks.on_fixed_drive)(drive) {
        return Err(Why::NotAllowed);
    }
    if !own_place(&path[..2], &below, checks.profile) {
        return Err(Why::NotAllowed);
    }
    // Every folder on the way: a junction put there after the scan would lead somewhere else.
    for depth in 1..below.len() {
        let folder = full_path(&path[..2], &below[..depth]);
        let meta = std::fs::symlink_metadata(place(&folder)).map_err(|e| unread(&e))?;
        if is_link(&meta) {
            return Err(Why::Link);
        }
        if !meta.is_dir() {
            return Err(Why::Changed);
        }
    }
    // `symlink_metadata` does not follow links.
    let real = place(path);
    let meta = std::fs::symlink_metadata(&real).map_err(|e| unread(&e))?;
    if is_link(&meta) {
        return Err(Why::Link);
    }
    if meta.is_dir() != is_folder {
        return Err(Why::Changed);
    }
    let newest = changed(&meta).ok_or(Why::Changed)?;
    if is_folder {
        return Ok(newest.max(deep_check(&real)?));
    }
    Ok(newest)
}

/// Why something could not be read: it is gone, or Windows does not let it be read now.
fn unread(error: &std::io::Error) -> Why {
    match error.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => Why::Changed,
        _ => Why::Busy,
    }
}

/// The later of a thing's change and creation, seconds since 1970; `None` when Windows says
/// neither, so its age is unknown.
fn changed(meta: &std::fs::Metadata) -> Option<u64> {
    let seconds = |time: std::io::Result<std::time::SystemTime>| {
        time.ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
    };
    seconds(meta.modified()).max(seconds(meta.created()))
}

/// Whether `meta` is of a link or any other reparse point (junction, mount point, cloud
/// placeholder, app alias): something that may stand for a thing elsewhere.
pub(crate) fn is_link(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_type().is_symlink() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

/// The newest change or creation inside `folder`; an error when it holds a link, something
/// unreadable or of unknown age, or more than [`DEEP_CHECK_LIMIT`] entries.
fn deep_check(folder: &Path) -> Result<u64, Why> {
    let mut newest = 0;
    let mut seen = 0usize;
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| unread(&e))? {
            let entry = entry.map_err(|e| unread(&e))?;
            seen += 1;
            if seen > DEEP_CHECK_LIMIT {
                return Err(Why::TooMany);
            }
            let meta = std::fs::symlink_metadata(entry.path()).map_err(|e| unread(&e))?;
            if is_link(&meta) {
                return Err(Why::Link);
            }
            newest = newest.max(changed(&meta).ok_or(Why::Changed)?);
            if meta.is_dir() {
                stack.push(entry.path());
            }
        }
    }
    Ok(newest)
}

/// Puts one file or folder in the Recycle Bin with Windows' own file operation; an error means it
/// did not go there. If Windows could only delete it for good (no Recycle Bin on that drive, too big for
/// it), the operation is stopped before that and the thing stays where it is; so does anything in
/// use. Nothing is ever deleted for good.
#[cfg(windows)]
pub fn to_recycle_bin(path: &Path) -> Result<(), Why> {
    bin::recycle(path)
}

/// Opens the Recycle Bin in Windows' own window, where the person can put things back or empty it.
/// `false` when Windows could not.
#[cfg(windows)]
pub fn open_recycle_bin() -> bool {
    bin::open(windows_core::w!("shell:RecycleBinFolder"))
}

/// Opens Windows' own advice on freeing space (Settings → System → Storage), where a previous Windows
/// and downloaded updates can be removed. `false` when Windows could not.
#[cfg(windows)]
pub fn open_storage_settings() -> bool {
    bin::open(windows_core::w!("ms-settings:storagerecommendations"))
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod bin {
    use super::Why;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOFX_RECYCLEONDELETE, FileOperation,
        IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem,
        SHCreateItemFromParsingName, ShellExecuteW, TSF_DELETE_RECYCLE_IF_POSSIBLE,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows_core::{HRESULT, HSTRING, PCWSTR, Ref, Result, implement, w};

    /// Watches the one delete: stops it if Windows would not recycle, and notes whether it did.
    #[implement(IFileOperationProgressSink)]
    struct Watch {
        recycled: Arc<AtomicBool>,
        /// Whether Windows was about to delete for good and was stopped.
        refused: Arc<AtomicBool>,
        /// Whether Windows has reported any deleted item yet.
        reported: AtomicBool,
    }

    impl IFileOperationProgressSink_Impl for Watch_Impl {
        fn PreDeleteItem(&self, flags: u32, _item: Ref<IShellItem>) -> Result<()> {
            // Without this flag Windows is about to delete for good: refuse.
            if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
                self.refused.store(true, Ordering::SeqCst);
                return Err(ERROR_CANCELLED.to_hresult().into());
            }
            Ok(())
        }

        fn PostDeleteItem(
            &self,
            _flags: u32,
            _item: Ref<IShellItem>,
            result: HRESULT,
            in_bin: Ref<IShellItem>,
        ) -> Result<()> {
            // The item in the Recycle Bin exists only when it was recycled. Should Windows report
            // more than one item, every one of them has to have gone there.
            let this = result.is_ok() && !in_bin.is_null();
            let first = !self.reported.swap(true, Ordering::SeqCst);
            if first {
                self.recycled.store(this, Ordering::SeqCst);
            } else if !this {
                self.recycled.store(false, Ordering::SeqCst);
            }
            Ok(())
        }

        fn StartOperations(&self) -> Result<()> {
            Ok(())
        }
        fn FinishOperations(&self, _result: HRESULT) -> Result<()> {
            Ok(())
        }
        fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
            Ok(())
        }
        fn PostRenameItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }
        fn PreMoveItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
        ) -> Result<()> {
            Ok(())
        }
        fn PostMoveItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }
        fn PreCopyItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
        ) -> Result<()> {
            Ok(())
        }
        fn PostCopyItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }
        fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
            Ok(())
        }
        fn PostNewItem(
            &self,
            _: u32,
            _: Ref<IShellItem>,
            _: &PCWSTR,
            _: &PCWSTR,
            _: u32,
            _: HRESULT,
            _: Ref<IShellItem>,
        ) -> Result<()> {
            Ok(())
        }
        fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
            Ok(())
        }
        fn ResetTimer(&self) -> Result<()> {
            Ok(())
        }
        fn PauseTimer(&self) -> Result<()> {
            Ok(())
        }
        fn ResumeTimer(&self) -> Result<()> {
            Ok(())
        }
    }

    pub(super) fn open(what: PCWSTR) -> bool {
        // SAFETY: every string is a constant; Windows says success with a number above 32.
        let opened = unsafe { ShellExecuteW(None, w!("open"), what, None, None, SW_SHOWNORMAL) };
        opened.0 as usize > 32
    }

    pub(super) fn recycle(path: &Path) -> std::result::Result<(), Why> {
        // SAFETY: COM is set up for this thread and taken down again only if this call set it up.
        let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let recycled = run(path).unwrap_or(Err(Why::Busy));
        if started.is_ok() {
            // SAFETY: matches the successful CoInitializeEx above.
            unsafe { CoUninitialize() };
        }
        recycled
    }

    fn run(path: &Path) -> Result<std::result::Result<(), Why>> {
        let recycled = Arc::new(AtomicBool::new(false));
        let refused = Arc::new(AtomicBool::new(false));
        let watch: IFileOperationProgressSink = Watch {
            recycled: Arc::clone(&recycled),
            refused: Arc::clone(&refused),
            reported: AtomicBool::new(false),
        }
        .into();
        // SAFETY: plain COM calls on objects this function owns; the path string outlives them.
        unsafe {
            let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            operation.SetOperationFlags(
                FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOFX_RECYCLEONDELETE,
            )?;
            let item: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
            operation.DeleteItem(&item, &watch)?;
            // A refused or failed delete makes this fail too; the answer is the watch's.
            let _ = operation.PerformOperations();
        }
        Ok(if recycled.load(Ordering::SeqCst) {
            Ok(())
        } else if refused.load(Ordering::SeqCst) {
            Err(Why::NoRoom)
        } else {
            Err(Why::Busy)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_use::InUse;
    use crate::opened::History;
    use crate::scan::FileNode;

    const DAY: u64 = 24 * 60 * 60;
    const NOW: u64 = 1_800_000_000;

    fn offer(
        tree: &FolderNode,
        drive: &str,
        profile: Option<&str>,
        in_use: &InUse,
    ) -> Vec<Candidate> {
        let base = Place {
            drive,
            below: &[],
            history: &History::default(),
            profile,
            in_use,
            around: None,
        };
        plan(tree, &base, NOW)
    }

    #[test]
    fn what_a_known_program_runs_from_is_not_offered() {
        let me = Some(r"C:\Users\artur");
        let mut in_use = InUse::default();
        let all = offer(&drive(), "C:", me, &in_use);
        // A program started from each offered place.
        for candidate in &all {
            in_use.add_program(&format!(r"{}\run.exe", candidate.path));
        }
        assert!(!all.is_empty());
        assert_eq!(offer(&drive(), "C:", me, &in_use), []);
    }

    fn file(name: &str, bytes: u64, age_days: u64) -> FileNode {
        FileNode {
            name: name.to_owned(),
            bytes,
            in_cloud: 0,
            modified: Some(NOW - age_days * DAY),
            accessed: None,
        }
    }

    fn folder(name: &str, files: Vec<FileNode>, folders: Vec<FolderNode>) -> FolderNode {
        let bytes = files.iter().map(|f| f.bytes).sum::<u64>()
            + folders.iter().map(|f| f.bytes).sum::<u64>();
        FolderNode {
            name: name.to_owned(),
            bytes,
            in_cloud: 0,
            file_count: 0,
            folder_count: 0,
            unreadable: false,
            files,
            folders,
        }
    }

    /// A drive with temp files old and new, a Chrome cache, installers, documents and Windows itself.
    fn drive() -> FolderNode {
        let temp = folder(
            "Temp",
            vec![file("old.log", 100, 30), file("new.log", 50, 1)],
            vec![
                folder("old-setup", vec![file("a.cab", 400, 20)], vec![]),
                folder(
                    "fresh-setup",
                    vec![file("b.cab", 300, 2), file("c.cab", 30, 40)],
                    vec![],
                ),
            ],
        );
        let cache = folder("Cache", vec![file("f_0001", 700, 0)], vec![]);
        let chrome = folder(
            "Chrome",
            vec![],
            vec![folder(
                "User Data",
                vec![],
                vec![folder("Default", vec![file("History", 90, 0)], vec![cache])],
            )],
        );
        let local = folder(
            "Local",
            vec![],
            vec![temp, folder("Google", vec![], vec![chrome])],
        );
        let downloads = folder(
            "Downloads",
            vec![file("setup.exe", 5_000, 400), file("movie.mkv", 9_000, 400)],
            vec![],
        );
        let documents = folder("Documents", vec![file("plan.docx", 20, 500)], vec![]);
        let artur = folder(
            "artur",
            vec![file("NTUSER.DAT", 10, 500)],
            vec![folder("AppData", vec![], vec![local]), downloads, documents],
        );
        let windows = folder(
            "Windows",
            vec![file("notepad.exe", 10, 900)],
            vec![folder("Temp", vec![file("cbs.log", 60, 10)], vec![])],
        );
        folder(
            "C:\\",
            vec![file("pagefile.sys", 9_999, 900)],
            vec![folder("Users", vec![], vec![artur]), windows],
        )
    }

    fn paths(plan: &[Candidate]) -> Vec<(&str, Group)> {
        plan.iter().map(|c| (c.path.as_str(), c.group)).collect()
    }

    fn mine() -> Vec<Candidate> {
        offer(&drive(), "C:", Some(r"C:\Users\artur"), &InUse::default())
    }

    #[test]
    fn offers_old_temp_files_caches_and_installers_only() {
        let found = mine();
        assert_eq!(
            paths(&found),
            [
                (r"C:\Users\artur\AppData\Local\Temp\old.log", Group::Temp),
                (r"C:\Users\artur\AppData\Local\Temp\old-setup", Group::Temp),
                (
                    r"C:\Users\artur\AppData\Local\Google\Chrome\User Data\Default\Cache",
                    Group::Caches
                ),
                (r"C:\Users\artur\Downloads\setup.exe", Group::Installers),
                (r"C:\Windows\Temp\cbs.log", Group::Temp),
            ]
        );
        let ids: Vec<usize> = found.iter().map(|c| c.id).collect();
        assert_eq!(ids, [0, 1, 2, 3, 4]);
        assert!(found[1].is_folder && !found[0].is_folder);
        assert_eq!(found[1].bytes, 400);
    }

    #[test]
    fn telegram_is_offered_and_caches_of_other_programs_only_told_about() {
        const MB: u64 = 1024 * 1024;
        let one = |name: &str, inside| folder(name, vec![], vec![inside]);
        let full = |name: &str, mb| folder(name, vec![file("data", mb * MB, 1)], vec![]);
        let account = folder(
            "user_data#2",
            vec![],
            vec![full("cache", 9), full("media_cache", 8)],
        );
        let tdata = folder("tdata", vec![file("key_datas", MB, 1)], vec![account]);
        let spotify = folder(
            "Spotify",
            vec![],
            vec![full("Storage", 60), full("Data", 10)],
        );
        let capcut = one(
            "CapCut",
            folder(
                "User Data",
                vec![],
                vec![full("Cache", 20), full("Projects", 900)],
            ),
        );
        let thumbs = vec![
            file("thumbcache_256.db", 80 * MB, 1),
            file("other.db", MB, 1),
        ];
        let explorer = one(
            "Microsoft",
            one("Windows", folder("Explorer", thumbs, vec![])),
        );
        let local = folder("Local", vec![], vec![spotify, capcut, explorer]);
        let appdata = folder(
            "AppData",
            vec![],
            vec![local, one("Roaming", one("Telegram Desktop", tdata))],
        );
        let tree = one("", one("Users", one("artur", appdata)));
        let me = Some(r"C:\Users\artur");
        let found = offer(&tree, "C:", me, &InUse::default());
        let telegram = r"C:\Users\artur\AppData\Roaming\Telegram Desktop\tdata\user_data#2";
        assert_eq!(
            paths(&found),
            [
                (format!(r"{telegram}\cache").as_str(), Group::Caches),
                (format!(r"{telegram}\media_cache").as_str(), Group::Caches),
            ]
        );
        let told = |profile| {
            let (history, in_use) = (History::default(), InUse::default());
            let at = Place {
                drive: "C:",
                below: &[],
                history: &history,
                profile,
                in_use: &in_use,
                around: None,
            };
            elsewhere(&tree, &at)
                .iter()
                .map(|e| (e.title, e.bytes / MB))
                .collect::<Vec<_>>()
        };
        // CapCut's is too small to mention.
        assert_eq!(told(me), [("Мініатюри Windows", 80), ("Spotify", 70)]);
        assert_eq!(told(Some(r"C:\Users\guest")), []);
    }

    #[test]
    fn a_fresh_temp_folder_is_left_whole() {
        // `fresh-setup` holds a file from 2 days ago, so its 40-day-old file stays too.
        assert!(mine().iter().all(|c| !c.path.contains("fresh-setup")));
    }

    #[test]
    fn other_people_s_profiles_are_never_offered() {
        let theirs = offer(&drive(), "C:", Some(r"C:\Users\guest"), &InUse::default());
        assert_eq!(paths(&theirs), [(r"C:\Windows\Temp\cbs.log", Group::Temp)]);
        let nobody = offer(&drive(), "C:", None, &InUse::default());
        assert_eq!(nobody.len(), 1);
        // The same name in another case is the same folder on Windows.
        assert_eq!(
            offer(&drive(), "C:", Some(r"c:\Users\ARTUR"), &InUse::default()).len(),
            5
        );
        // The same name on another drive is not this person's profile (an old Windows, say).
        let elsewhere = offer(&drive(), "D:", Some(r"C:\Users\artur"), &InUse::default());
        assert!(elsewhere.iter().all(|c| !c.path.contains("Users")));
    }

    #[test]
    fn a_folder_with_anything_of_unknown_age_is_not_old() {
        let mut odd = folder("x", vec![file("a", 1, 30)], vec![]);
        odd.files.push(FileNode {
            modified: None,
            ..file("b", 1, 0)
        });
        assert_eq!(newest_change(&odd), None);
        let mut locked = folder(
            "y",
            vec![file("a", 1, 30)],
            vec![folder("z", vec![], vec![])],
        );
        locked.folders[0].unreadable = true;
        assert_eq!(newest_change(&locked), None);
        assert_eq!(
            newest_change(&folder("ok", vec![file("a", 1, 30)], vec![])),
            Some(NOW - 30 * DAY)
        );
    }

    #[test]
    fn groups_the_plan_for_the_screen() {
        let groups = summarize(&mine(), 1);
        let names: Vec<Group> = groups.iter().map(|g| g.group).collect();
        assert_eq!(names, [Group::Temp, Group::Caches, Group::Installers]);
        let temp = &groups[0];
        assert_eq!(temp.bytes, 100 + 400 + 60);
        assert_eq!(temp.ids.len(), 3);
        // The biggest one only.
        let sizes: Vec<u64> = temp.items.iter().map(|c| c.bytes).collect();
        assert_eq!(sizes, [400]);
        assert!(!groups[2].on_by_default);
        assert!(summarize(&[], 5).is_empty());
    }

    #[test]
    fn every_installer_is_listed_for_the_person() {
        let many: Vec<Candidate> = (0..5)
            .map(|id| Candidate {
                id,
                group: Group::Installers,
                path: format!(r"C:\Users\a\Downloads\{id}.exe"),
                is_folder: false,
                bytes: 10,
                newest: None,
            })
            .collect();
        assert_eq!(summarize(&many, 2)[0].items.len(), 5);
    }

    #[test]
    fn installers_wait_for_the_person() {
        assert!(Group::Temp.on_by_default());
        assert!(Group::Caches.on_by_default());
        assert!(!Group::Installers.on_by_default());
    }

    #[test]
    fn a_reason_has_the_same_name_everywhere() {
        use Why::*;
        for why in [Changed, Busy, NoRoom, TooMany, Link, NotAllowed, LastCopy] {
            let json = serde_json::to_value(why).expect("serializes");
            assert_eq!(json, why.code());
        }
    }

    #[test]
    fn a_temp_item_of_unknown_age_stays() {
        assert!(!old_enough(Group::Temp, None, NOW));
        assert!(old_enough(Group::Temp, Some(NOW - 8 * DAY), NOW));
        assert!(!old_enough(Group::Temp, Some(NOW - 6 * DAY), NOW));
        assert!(old_enough(Group::Caches, None, NOW));
    }

    #[test]
    fn protected_places_are_never_offered() {
        for path in [
            r"C:\",
            r"C:\Windows",
            r"D:\Program Files (x86)",
            r"C:\ProgramData",
            r"C:\Users",
            r"C:\Users\artur",
            r"C:\Users\artur\AppData",
            r"C:\Users\artur\AppData\Local",
            r"C:\Users\artur\AppData\Roaming",
            r"C:\Users\artur\AppData\Local\Temp",
            r"C:\Users\artur\Downloads",
            r"C:\Users\artur\Pictures",
            r"C:\Users\artur\OneDrive - Work",
            r"C:\Windows\Temp",
            // Everything inside, not only the folders themselves.
            r"C:\Program Files\App\app.dll",
            r"C:\Program Files\App\Cache",
            r"C:\ProgramData\App\x",
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Users\artur\Documents\plan.docx",
            r"C:\Users\artur\Desktop\code\__pycache__",
            r"C:\Users\artur\OneDrive\Documents\a\b.txt",
            r"C:\Users\artur\AppData\Roaming\App\settings.json",
            r"C:\Users\artur\AppData\Local\Google\Chrome\User Data\Default\History",
            r"C:\Users\artur\NTUSER.DAT",
            r"C:\Windows\WinSxS\x",
            r"C:\Windows\System32\drivers",
            r"C:\pagefile.sys",
            r"C:\$Recycle.Bin",
        ] {
            assert!(is_protected(path), "{path}");
        }
        for path in [
            r"C:\Users\artur\AppData\Local\Temp\a.log",
            r"C:\Users\artur\AppData\Local\CrashDumps",
            r"C:\Users\artur\AppData\Local\Google\Chrome\User Data\Default\Cache",
            r"C:\Users\artur\AppData\Local\Mozilla\Firefox\Profiles\x\cache2",
            r"C:\Users\artur\Downloads\setup.exe",
            r"C:\Users\artur\code\__pycache__",
            r"C:\Windows\Temp\cbs.log",
            r"D:\Games",
        ] {
            assert!(!is_protected(path), "{path}");
        }
    }

    /// Files for Windows-style paths (`C:\…`), made under the test's own temp folder: the second
    /// check reads the real files, while the rules see the Windows path.
    struct Fake {
        root: tempfile::TempDir,
        /// "Now" for these tests: a month ahead of the clock, so files made now (whose creation
        /// time is now and cannot be set on every system) are a month old.
        now: u64,
    }

    impl Fake {
        fn new() -> Self {
            let clock = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_secs();
            Fake {
                root: tempfile::tempdir().expect("temp dir"),
                now: clock + 30 * DAY,
            }
        }

        /// Makes the file for the Windows path `windows`, changed `age_days` before `now`.
        fn make(&self, windows: &str, age_days: u64) -> PathBuf {
            let real = self.real(windows);
            std::fs::create_dir_all(real.parent().expect("parent")).expect("mkdir");
            std::fs::write(&real, b"x").expect("write");
            let when =
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(self.now - age_days * DAY);
            std::fs::File::options()
                .write(true)
                .open(&real)
                .and_then(|f| f.set_modified(when))
                .expect("set time");
            real
        }

        fn real(&self, windows: &str) -> PathBuf {
            below_drive(windows)
                .iter()
                .fold(self.root.path().to_path_buf(), |path, part| path.join(part))
        }

        /// Runs the clean-up with every drive fixed, `a` as the person's profile, and a fake
        /// Recycle Bin that removes what it gets.
        fn clean(&self, chosen: &[&Candidate], sent: &mut Vec<PathBuf>) -> Outcome {
            self.clean_on(chosen, &|_| true, sent)
        }

        fn clean_on(
            &self,
            chosen: &[&Candidate],
            fixed: &dyn Fn(&str) -> bool,
            sent: &mut Vec<PathBuf>,
        ) -> Outcome {
            let checks = Checks {
                on_fixed_drive: fixed,
                profile: Some(r"C:\Users\a"),
            };
            recycle_at(
                chosen,
                self.now,
                &checks,
                &|windows| self.real(windows),
                |path| {
                    sent.push(path.to_path_buf());
                    if path.is_dir() {
                        std::fs::remove_dir_all(path)
                    } else {
                        std::fs::remove_file(path)
                    }
                    .map_err(|_| Why::Busy)
                },
                |_| true,
            )
        }
    }

    fn temp_file(id: usize, windows: &str) -> Candidate {
        Candidate {
            id,
            group: Group::Temp,
            path: windows.to_owned(),
            is_folder: false,
            bytes: 1,
            newest: None,
        }
    }

    fn temp_folder(id: usize, windows: &str) -> Candidate {
        Candidate {
            is_folder: true,
            ..temp_file(id, windows)
        }
    }

    fn reasons(outcome: &Outcome) -> Vec<Why> {
        outcome.left.iter().map(|left| left.why).collect()
    }

    const TEMP: &str = r"C:\Users\a\AppData\Local\Temp";

    #[test]
    fn checks_every_path_again_before_the_recycle_bin() {
        let fake = Fake::new();
        let old = format!(r"{TEMP}\old.log");
        let young = format!(r"{TEMP}\young.log");
        fake.make(&old, 30);
        fake.make(&young, 1); // changed since the scan
        let candidates = [
            temp_file(0, &old),
            temp_file(1, &young),
            temp_file(2, &format!(r"{TEMP}\gone.log")),
            temp_file(3, r"C:\Windows"),
            temp_file(4, r"C:\Users\a\Documents\x.log"),
            // Someone else's profile, even with the same layout.
            temp_file(5, r"C:\Users\b\AppData\Local\Temp\x.log"),
            // Names Windows would read as another place.
            temp_file(6, r"C:\Users\a\AppData\Local\Temp\..\..\Roaming\x.log"),
            temp_file(7, r"C:\Users\a\AppData\Local\Temp.\x.log"),
            temp_file(8, r"C:/Users/a/AppData/Local/Temp/x.log"),
            // Asked twice: goes once.
            temp_file(9, &old),
        ];
        let chosen: Vec<&Candidate> = candidates.iter().collect();
        let mut sent = Vec::new();
        let outcome = fake.clean(&chosen, &mut sent);
        assert_eq!(sent, [fake.real(&old)]);
        assert_eq!((outcome.recycled, outcome.recycled_bytes), (1, 1));
        assert_eq!(outcome.gone.len(), 1);
        assert_eq!(outcome.gone[0].path, old);
        use Why::{Changed, NotAllowed};
        assert_eq!(
            reasons(&outcome),
            [
                Changed, Changed, NotAllowed, NotAllowed, NotAllowed, NotAllowed, NotAllowed,
                NotAllowed
            ]
        );
        assert_eq!(outcome.left[0].path, young);
        assert_eq!(outcome.not_reached, 0);
    }

    #[test]
    fn a_folder_is_walked_again() {
        let fake = Fake::new();
        let fine = format!(r"{TEMP}\fine");
        let fresh = format!(r"{TEMP}\fresh");
        fake.make(&format!(r"{fine}\a\b.cab"), 30);
        fake.make(&format!(r"{fresh}\old.cab"), 30);
        fake.make(&format!(r"{fresh}\deep\new.cab"), 2); // written after the scan
        let candidates = [temp_folder(0, &fine), temp_folder(1, &fresh)];
        let chosen: Vec<&Candidate> = candidates.iter().collect();
        let mut sent = Vec::new();
        let outcome = fake.clean(&chosen, &mut sent);
        assert_eq!(sent, [fake.real(&fine)]);
        assert_eq!(outcome.recycled, 1);
        assert_eq!(reasons(&outcome), [Why::Changed]);
    }

    #[test]
    fn nothing_goes_from_a_drive_that_is_not_fixed() {
        let fake = Fake::new();
        let old = format!(r"{TEMP}\old.log");
        fake.make(&old, 30);
        let candidate = temp_file(0, &old);
        let mut sent = Vec::new();
        let outcome = fake.clean_on(&[&candidate], &|_| false, &mut sent);
        assert!(sent.is_empty());
        assert_eq!(reasons(&outcome), [Why::NotAllowed]);
    }

    #[test]
    fn what_windows_could_not_recycle_counts_as_left() {
        let fake = Fake::new();
        let old = format!(r"{TEMP}\old.log");
        fake.make(&old, 30);
        let candidate = temp_file(0, &old);
        let checks = Checks {
            on_fixed_drive: &|_| true,
            profile: Some(r"C:\Users\a"),
        };
        let outcome = recycle_at(
            &[&candidate],
            fake.now,
            &checks,
            &|w| fake.real(w),
            |_| Err(Why::NoRoom),
            |_| true,
        );
        assert_eq!((outcome.recycled, outcome.recycled_bytes), (0, 0));
        assert_eq!(reasons(&outcome), [Why::NoRoom]);
        assert!(fake.real(&old).exists());
    }

    #[test]
    fn stops_when_asked_and_says_how_many_were_not_reached() {
        let fake = Fake::new();
        let all: Vec<Candidate> = (0..4)
            .map(|id| temp_file(id, &format!(r"{TEMP}\{id}.log")))
            .collect();
        for candidate in &all {
            fake.make(&candidate.path, 30);
        }
        let chosen: Vec<&Candidate> = all.iter().collect();
        let checks = Checks {
            on_fixed_drive: &|_| true,
            profile: Some(r"C:\Users\a"),
        };
        let mut heard = Vec::new();
        let outcome = recycle_at(
            &chosen,
            fake.now,
            &checks,
            &|w| fake.real(w),
            |_| Ok(()),
            |done| {
                heard.push(done);
                done < 2
            },
        );
        assert_eq!(heard, [0, 1, 2]);
        assert_eq!((outcome.recycled, outcome.not_reached), (2, 2));
        assert!(outcome.left.is_empty());
    }

    #[test]
    fn python_caches_among_documents_are_not_offered() {
        let made = |name: &str| folder(name, vec![file("a.pyc", 5, 30)], vec![]);
        let artur = folder(
            "artur",
            vec![],
            vec![
                folder("Documents", vec![], vec![made("__pycache__")]),
                folder("code", vec![], vec![made("__pycache__")]),
            ],
        );
        let tree = folder("C:\\", vec![], vec![folder("Users", vec![], vec![artur])]);
        assert_eq!(
            paths(&offer(
                &tree,
                "C:",
                Some(r"C:\Users\artur"),
                &InUse::default()
            )),
            [(r"C:\Users\artur\code\__pycache__", Group::Caches)]
        );
    }

    #[cfg(unix)]
    #[test]
    fn links_are_never_followed() {
        use std::os::unix::fs::symlink;
        let fake = Fake::new();
        let keep = fake.make(r"C:\Users\a\Documents\keep.txt", 30);
        let docs = keep.parent().expect("documents").to_path_buf();

        // The thing itself is a link.
        let link = format!(r"{TEMP}\link.log");
        std::fs::create_dir_all(fake.real(TEMP)).expect("mkdir");
        symlink(&keep, fake.real(&link)).expect("symlink");
        // A folder on the way was swapped for a link to Documents after the scan.
        let swapped = format!(r"{TEMP}\swapped");
        symlink(&docs, fake.real(&swapped)).expect("symlink");
        // A folder holds a link inside.
        let holder = format!(r"{TEMP}\holder");
        fake.make(&format!(r"{holder}\a.cab"), 30);
        symlink(&docs, fake.real(&format!(r"{holder}\to-docs"))).expect("symlink");

        let candidates = [
            temp_file(0, &link),
            temp_file(1, &format!(r"{swapped}\keep.txt")),
            temp_folder(2, &holder),
        ];
        let chosen: Vec<&Candidate> = candidates.iter().collect();
        let mut sent = Vec::new();
        let outcome = fake.clean(&chosen, &mut sent);
        assert!(sent.is_empty(), "{sent:?}");
        assert_eq!(reasons(&outcome), [Why::Link; 3]);
        assert!(keep.exists());
    }
}
