//! The window: it only passes requests to `cleaner_core` and sends answers back.

use cleaner_core::AppInfo;
use cleaner_core::categories::{Category, CategoryTotal, category_totals};
use cleaner_core::changes::{self, Changes, Sizes};
use cleaner_core::classify::{below_drive, classify, drive_of, is_for_looking};
use cleaner_core::clean::{
    Candidate, Checks, CleanupOffer, Outcome, Why, elsewhere, plan, recycle, summarize,
};
use cleaner_core::crowded::{self, Crowded};
use cleaner_core::drives::Drive;
use cleaner_core::drives::is_fixed;
use cleaner_core::duplicates::{self, Found, SameSize, Search, Twins, recycle_copies};
use cleaner_core::elevation::{
    RelaunchError, drive_to_scan, is_elevated, relaunch_elevated, runs_as_signed_in_person,
};
use cleaner_core::fast_scan::scan_best;
use cleaner_core::history::{self, Gone, Past, Record};
use cleaner_core::in_use::InUse;
use cleaner_core::kept::{self, About};
use cleaner_core::leftovers::{Failure, Store};
use cleaner_core::opened::History;
use cleaner_core::personal::{self, Choices, Personal, Theme};
use cleaner_core::pick::{Picked, around, recycle_picked, recycle_several, refusal};
use cleaner_core::programs::{self, Programs};
use cleaner_core::put_back::{Bin, PutBack, put_back as put_back_from};
use cleaner_core::scan::{
    Biggest, FolderNode, Listing, Place, ScanError, ScanProgress, ScanSummary, find_folder,
    largest_files, list_entries, note_personal, worth_a_look,
};
use cleaner_core::stale;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_updater::{Update, UpdaterExt};

/// How many entries of one folder the folder view gets at most.
const ENTRIES_LIMIT: usize = 300;
/// How many of the biggest files the list shows.
const LARGEST_FILES_LIMIT: usize = 100;
/// How often the window gets the scan's counters.
const PROGRESS_EVERY: Duration = Duration::from_millis(150);

/// The scan that is running now, if any (only one at a time), and the tree of the last finished one.
#[derive(Default)]
struct Scans {
    current: Mutex<Option<Arc<ScanProgress>>>,
    last: Mutex<Option<Arc<LastScan>>>,
    /// What the "can be cleaned" screen offered last, with the generation it was made in; only
    /// these can be sent to the Recycle Bin, and only while no newer scan has started.
    plan: Mutex<Option<KeptPlan>>,
    /// Goes up with every scan, so a plan from an older tree is never cleaned.
    generation: AtomicU64,
    /// Numbers each plan, so a choice is applied only to the very plan it was made on.
    plans: AtomicU64,
    /// The scan generation whose tree has been cleaned: its sizes are out of date, so it gets no
    /// new plan until the next scan.
    cleaned: AtomicU64,
    /// Set to stop the clean-up that runs now.
    stop_cleanup: AtomicBool,
    /// Held while a scan is written to its file or that file goes, so the two never mix.
    keeping: Mutex<()>,
    /// The search for equal files that runs now, if any.
    search: Mutex<Option<Arc<Search>>>,
}

/// The plan the screen shows: its own number, the scan generation it came from, and its items.
struct KeptPlan {
    token: u64,
    generation: u64,
    found: Arc<Vec<Candidate>>,
}

/// A finished scan: its tree, where it lies, and this computer's hints on when things were opened.
struct LastScan {
    /// Changes only when a thing picked by hand goes to the Recycle Bin.
    tree: RwLock<FolderNode>,
    drive: String,
    base: Vec<String>,
    history: History,
    /// The programs and main folders in use when the scan ended.
    in_use: InUse,
    profile: Option<String>,
    /// When the scan began, seconds since 1970.
    began: u64,
    /// The sizes of an earlier scan, to tell what has grown since.
    earlier: Option<Sizes>,
    /// The equal files found last; only these can go through `recycle_duplicates`.
    twins: Mutex<Arc<Vec<Twins>>>,
    /// Set once something has left or come back, so this scan is no longer worth keeping.
    outdated: AtomicBool,
    /// The personal folders, looked for when first asked and again after a change.
    personal: Mutex<Option<Arc<Personal>>>,
}

impl LastScan {
    fn new(
        about: &About,
        tree: FolderNode,
        history: History,
        in_use: InUse,
        earlier: Option<Sizes>,
    ) -> Self {
        LastScan {
            tree: RwLock::new(tree),
            drive: drive_of(&about.root),
            base: below_drive(&about.root),
            history,
            in_use,
            profile: own_profile(),
            began: about.began,
            earlier,
            outdated: AtomicBool::new(false),
            twins: Mutex::default(),
            personal: Mutex::default(),
        }
    }

    /// Where the folder at `below` (names below the drive) lies.
    fn place<'a>(&'a self, below: &'a [String]) -> Place<'a> {
        Place {
            drive: &self.drive,
            below,
            history: &self.history,
            profile: self.profile.as_deref(),
            in_use: &self.in_use,
            around: None,
        }
    }

    /// The full Windows path of `name` in the folder at `folders` below the scanned root, if the scan
    /// has it, and whether it is a folder.
    fn find(&self, folders: &[String], name: &str) -> Option<Picked> {
        let tree = self.tree.read().ok()?;
        let parent = find_folder(&tree, folders)?;
        let folder = parent.folders.iter().find(|f| f.name == name);
        let bytes = match folder {
            Some(folder) => folder.bytes,
            None => parent.files.iter().find(|f| f.name == name)?.bytes,
        };
        Some(Picked {
            path: self.path(folders, name),
            is_folder: folder.is_some(),
            bytes,
        })
    }

    /// The full Windows path of `name` in the folder at `folders` below the scanned root.
    fn path(&self, folders: &[String], name: &str) -> String {
        format!("{}\\{}", self.drive, self.below(folders, name).join("\\"))
    }

    /// The names from the drive down to `name`.
    fn below(&self, folders: &[String], name: &str) -> Vec<String> {
        let mut below: Vec<String> = self.base.iter().chain(folders).cloned().collect();
        below.push(name.to_owned());
        below
    }

    /// The personal folders of this scan.
    fn personal(&self, app: &AppHandle) -> Option<Arc<Personal>> {
        let mut kept = self.personal.lock().ok()?;
        if kept.is_none() {
            let choices = Choices::read(&data_file(app, PERSONAL)?);
            let tree = self.tree.read().ok()?;
            let found = Personal::find(&tree, &self.place(&self.base), &choices);
            *kept = Some(Arc::new(found));
        }
        kept.clone()
    }

    /// Has the personal folders looked for anew: the tree or the person's choices have changed.
    fn forget_personal(&self) {
        if let Ok(mut kept) = self.personal.lock() {
            *kept = None;
        }
    }

    /// Whether the rules let the person pick it.
    fn may_go(&self, folders: &[String], name: &str) -> bool {
        let Ok(tree) = self.tree.read() else {
            return false;
        };
        let Some(parent) = find_folder(&tree, folders) else {
            return false;
        };
        let folder = parent.folders.iter().find(|f| f.name == name);
        let below = self.below(folders, name);
        let class = classify(&below, folder.is_some());
        let at = self.place(&self.base);
        let at = Place {
            around: around(&tree, folders, &at),
            ..at
        };
        refusal(&at, &below, class, folder).is_none()
    }
}

/// Marks the scan as running until dropped, so every way out of `start_scan` frees the slot.
struct RunningScan<'a>(&'a Scans);

impl Drop for RunningScan<'_> {
    fn drop(&mut self) {
        if let Ok(mut current) = self.0.current.lock() {
            *current = None;
        }
    }
}

/// Stops the progress thread when dropped.
struct StopFlag(Arc<AtomicBool>);

impl Drop for StopFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
fn app_info() -> AppInfo {
    cleaner_core::app_info()
}

/// Asking Windows about a disconnected network drive can take seconds, so this runs off the window's thread.
#[tauri::command]
async fn list_drives() -> Vec<Drive> {
    tauri::async_runtime::spawn_blocking(cleaner_core::drives::list_drives)
        .await
        .unwrap_or_default()
}

/// Scans `root` (a drive such as `C:\` or a folder) and sends `scan-progress` events while it runs.
/// With administrator rights a whole NTFS drive is read through its table of files, which is faster.
/// Errors are short codes the window turns into words: `busy`, `not_a_folder`, `cancelled`, `failed`.
#[tauri::command]
async fn start_scan(
    app: AppHandle,
    scans: State<'_, Scans>,
    root: String,
) -> Result<ScanSummary, String> {
    let progress = Arc::new(ScanProgress::default());
    {
        let mut current = scans.current.lock().map_err(|_| "failed".to_owned())?;
        if current.is_some() {
            return Err("busy".into());
        }
        *current = Some(Arc::clone(&progress));
    }
    let _running = RunningScan(&scans);
    // A search in the old tree is of no use any more, and it holds that tree.
    cancel_duplicates(app.state());
    // Free the previous tree before building a new one: on a full drive it can take hundreds of MB.
    if let Ok(mut last) = scans.last.lock() {
        *last = None;
    }
    // A plan from the old tree must not be cleaned after a new scan.
    scans.generation.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut plan) = scans.plan.lock() {
        *plan = None;
    }

    let done = Arc::new(AtomicBool::new(false));
    let _stop_ticker = StopFlag(Arc::clone(&done));
    {
        let (app, progress, done) = (app.clone(), Arc::clone(&progress), Arc::clone(&done));
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                // The window may be closing; a lost progress event does no harm.
                let _ = app.emit("scan-progress", progress.snapshot());
                std::thread::sleep(PROGRESS_EVERY);
            }
        });
    }

    let started = Instant::now();
    let began = now_seconds();
    let result = {
        let (root, progress) = (root.clone(), Arc::clone(&progress));
        let base = below_drive(&root);
        // The hints on opening are read with the scan, so the folder view needs no second wait.
        tauri::async_runtime::spawn_blocking(move || {
            std::thread::scope(|scope| {
                // Asking Windows about its programs takes seconds, so it goes along with the scan. A
                // failure there fails the scan: without the answer nothing may be offered.
                let in_use = scope.spawn(InUse::gather);
                scan_best(Path::new(&root), &progress).map(|found| {
                    let totals = category_totals(&found.0, &base);
                    let in_use = in_use.join().expect("the look at programs did not finish");
                    (found, History::gather(), in_use, totals)
                })
            })
        })
        .await
    };
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    match result {
        Ok(Ok(((tree, method), history, in_use, totals))) => {
            let about = About {
                root,
                began,
                ended: now_seconds(),
                elapsed_ms,
                skipped: progress.snapshot().skipped,
                method,
            };
            let sizes = Sizes::of(&about.root, began, method, &tree);
            let earlier = compared(&app, &sizes);
            let summary = summary_of(&about, &tree, totals);
            let scan = LastScan::new(&about, tree, history, in_use, earlier);
            let scan = Arc::new(scan);
            if let Ok(mut last) = scans.last.lock() {
                *last = Some(Arc::clone(&scan));
            }
            // The window need not wait for this.
            std::thread::spawn(move || keep_scan(&app, &scan, &about));
            Ok(summary)
        }
        Ok(Err(ScanError::NotAFolder)) => Err("not_a_folder".into()),
        Ok(Err(ScanError::Cancelled)) => Err("cancelled".into()),
        Err(_) => Err("failed".into()),
    }
}

fn summary_of(about: &About, tree: &FolderNode, totals: Vec<CategoryTotal>) -> ScanSummary {
    ScanSummary::new(
        about.root.clone(),
        tree,
        about.skipped,
        about.elapsed_ms,
        about.method,
        totals,
    )
}

/// The file that keeps the last scan of the drive `root`; `None` for a folder, whose scans are not kept.
fn kept_file(app: &AppHandle, root: &str) -> Option<PathBuf> {
    let drive = drive_of(root);
    let letter = drive.get(..1).filter(|_| below_drive(root).is_empty())?;
    data_file(app, &format!("scan-{letter}.kept"))
}

/// Writes the scan to its file, unless something has changed since. A scan that can't be kept only means
/// that the next start waits for a new one.
fn keep_scan(app: &AppHandle, scan: &LastScan, about: &About) {
    let scans = app.state::<Scans>();
    let (Some(file), Ok(_keeping)) = (kept_file(app, &about.root), scans.keeping.lock()) else {
        return;
    };
    if let Ok(tree) = scan.tree.read()
        && !scan.outdated.load(Ordering::SeqCst)
    {
        let _ = kept::write(&file, about, &tree);
    }
}

/// Things are about to leave the drives or come back, so no kept scan is true any more.
fn forget_kept(app: &AppHandle) {
    let scans = app.state::<Scans>();
    if let Ok(last) = last_scan(&scans) {
        last.outdated.store(true, Ordering::SeqCst);
    }
    if let Ok(_keeping) = scans.keeping.lock() {
        for letter in 'A'..='Z' {
            if let Some(file) = kept_file(app, &format!("{letter}:\\")) {
                // Mostly there is none.
                let _ = std::fs::remove_file(file);
            }
        }
    }
}

/// The last scan of a drive, taken from its file, and when it ended.
#[derive(serde::Serialize)]
struct KeptScan {
    at: u64,
    summary: ScanSummary,
}

/// Takes up the last scan of the drive `root` if it is recent, as if it had just ended; `None` when there is
/// none. Errors: `busy`, `failed`.
#[tauri::command]
async fn open_kept_scan(
    app: AppHandle,
    scans: State<'_, Scans>,
    root: String,
) -> Result<Option<KeptScan>, String> {
    {
        let mut current = scans.current.lock().map_err(|_| "failed".to_owned())?;
        if current.is_some() {
            return Err("busy".into());
        }
        *current = Some(Arc::default());
    }
    let _running = RunningScan(&scans);
    let worker = app.clone();
    let opened = tauri::async_runtime::spawn_blocking(move || {
        let (about, tree) = kept::read(&kept_file(&worker, &root)?, &root, now_seconds())?;
        // Only the sizes come from the file; what is in use and was opened is asked anew.
        let (in_use, history) = (InUse::gather(), History::gather());
        let sizes = Sizes::of(&about.root, about.began, about.method, &tree);
        let earlier = data_file(&worker, SIZES).and_then(|file| changes::earlier(&file, &sizes));
        let summary = summary_of(&about, &tree, category_totals(&tree, &[]));
        let scan = LastScan::new(&about, tree, history, in_use, earlier);
        Some((scan, about.ended, summary))
    })
    .await
    .map_err(|_| "failed".to_owned())?;
    let Some((scan, at, summary)) = opened else {
        return Ok(None);
    };
    cancel_duplicates(app.state());
    scans.generation.fetch_add(1, Ordering::SeqCst);
    *scans.plan.lock().map_err(|_| "failed".to_owned())? = None;
    *scans.last.lock().map_err(|_| "failed".to_owned())? = Some(Arc::new(scan));
    Ok(Some(KeptScan { at, summary }))
}

/// The drive this copy was started to scan at once, after a restart with administrator rights.
#[tauri::command]
fn asked_to_scan() -> Option<String> {
    drive_to_scan(std::env::args())
}

/// Whether the program runs with administrator rights, so a whole NTFS drive is scanned the fast way.
#[tauri::command]
fn fast_mode() -> bool {
    is_elevated()
}

/// Starts the program again with administrator rights, to scan `root`, and closes this copy. Windows asks the person
/// first, and waiting for the answer must not freeze the window. Errors: `declined`, `failed`.
#[tauri::command]
async fn restart_as_admin(app: AppHandle, root: String) -> Result<(), String> {
    let asked = tauri::async_runtime::spawn_blocking(move || relaunch_elevated(&root))
        .await
        .map_err(|_| "failed".to_owned())?;
    match asked {
        Ok(()) => {
            app.exit(0);
            Ok(())
        }
        Err(RelaunchError::Declined) => Err("declined".into()),
        Err(RelaunchError::Failed) => Err("failed".into()),
    }
}

/// Stops the running scan, if there is one.
#[tauri::command]
fn cancel_scan(scans: State<'_, Scans>) {
    if let Ok(current) = scans.current.lock()
        && let Some(progress) = current.as_ref()
    {
        progress.cancel();
    }
}

/// The last scan's tree, shared so the lock is held only for a moment.
fn last_scan(scans: &Scans) -> Result<Arc<LastScan>, String> {
    let last = scans.last.lock().map_err(|_| "failed".to_owned())?;
    last.clone().ok_or_else(|| "no_scan".to_owned())
}

/// The contents of one folder of the last scan; `path` is folder names from the scanned root down.
/// Errors: `no_scan` (nothing scanned yet), `not_found` (no such folder), `failed`.
#[tauri::command]
async fn folder_entries(scans: State<'_, Scans>, path: Vec<String>) -> Result<Listing, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        let tree = last.tree.read().map_err(|_| "failed")?;
        let folder = find_folder(&tree, &path).ok_or("not_found")?;
        let at: Vec<String> = last.base.iter().chain(&path).cloned().collect();
        let place = Place {
            around: around(&tree, &path, &last.place(&last.base)),
            ..last.place(&at)
        };
        Ok(list_entries(folder, &place, ENTRIES_LIMIT))
    })
    .await
    .map_err(|_| "failed".to_owned())?
}

/// The biggest files anywhere in the last scan; a full drive takes a moment, so it runs off the window's thread.
/// `only` keeps to one group of the overview, `named` to names with these words. Without `all` and `named`
/// only those worth a look: at least 1 GB and the person's to clean. Errors: `no_scan`, `failed`.
#[tauri::command]
async fn biggest_files(
    app: AppHandle,
    scans: State<'_, Scans>,
    only: Option<Category>,
    named: String,
    all: bool,
) -> Result<Biggest, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        let personal = last.personal(&app).ok_or("failed")?;
        let tree = last.tree.read().map_err(|_| "failed")?;
        let at = last.place(&last.base);
        let mut biggest = if all || !named.trim().is_empty() {
            Biggest {
                files: largest_files(&tree, &at, LARGEST_FILES_LIMIT, only, &named),
                ..Biggest::default()
            }
        } else {
            worth_a_look(&tree, &at, LARGEST_FILES_LIMIT, only)
        };
        note_personal(&mut biggest.files, &at, &personal);
        Ok(biggest)
    })
    .await
    .map_err(|_| "failed".to_owned())?
}

/// The earlier scan to compare this one with, if any; this one is written down for the next. A file that
/// can't be written only means there is nothing to compare with next time.
fn compared(app: &AppHandle, now: &Sizes) -> Option<Sizes> {
    let file = data_file(app, SIZES)?;
    let earlier = changes::earlier(&file, now);
    let _ = changes::keep(&file, now);
    earlier
}

/// What grew and shrank since an earlier scan; nothing when there is none to compare with. Errors:
/// `no_scan`, `failed`.
#[tauri::command]
async fn what_changed(scans: State<'_, Scans>) -> Result<Option<Changes>, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        let tree = last.tree.read().map_err(|_| "failed")?;
        let base = last.place(&last.base);
        let earlier = last.earlier.as_ref();
        Ok(earlier.map(|old| changes::changes(&tree, &base, old)))
    })
    .await
    .map_err(|_| "failed".to_owned())?
}

/// The folders with thousands of small files. Errors: `no_scan`, `failed`.
#[tauri::command]
async fn crowded_folders(scans: State<'_, Scans>) -> Result<Vec<Crowded>, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        let tree = last.tree.read().map_err(|_| "failed")?;
        Ok(crowded::find(&tree, &last.place(&last.base)))
    })
    .await
    .map_err(|_| "failed".to_owned())?
}

/// What was neither opened nor changed for `days` days. Errors: `no_scan`, `failed`.
#[tauri::command]
async fn old_things(
    app: AppHandle,
    scans: State<'_, Scans>,
    days: u32,
) -> Result<stale::Found, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        let personal = last.personal(&app).ok_or("failed")?;
        let tree = last.tree.read().map_err(|_| "failed")?;
        let before = now_seconds().saturating_sub(u64::from(days) * 24 * 60 * 60);
        Ok(stale::find(
            &tree,
            &last.place(&last.base),
            &personal,
            before,
        ))
    })
    .await
    .map_err(|_| "failed".to_owned())?
}

/// The games and programs on the scanned drive, as this computer knows them now. Errors: `no_scan`, `failed`.
#[tauri::command]
async fn installed_programs(scans: State<'_, Scans>) -> Result<Programs, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        let known = programs::Known::gather();
        let tree = last.tree.read().map_err(|_| "failed")?;
        Ok(programs::find(&tree, &last.place(&last.base), &known))
    })
    .await
    .map_err(|_| "failed".to_owned())?
}

/// Opens a game's page in Steam or Windows' list of programs, where the person can remove it.
#[tauri::command]
fn open_remover(steam: Option<u32>) -> bool {
    #[cfg(windows)]
    {
        programs::open_remover(steam)
    }
    #[cfg(not(windows))]
    {
        let _ = steam;
        false
    }
}

/// How many of each group's biggest items the screen lists.
const CLEANUP_SHOWN: usize = 200;

fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The person's own folder, `C:\Users\artur`, from `USERPROFILE`. Only that profile is ever
/// cleaned; without it, none is.
fn own_profile() -> Option<String> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let below = below_drive(&profile);
    let plain = !drive_of(&profile).is_empty()
        && below.len() == 2
        && below[0].eq_ignore_ascii_case("Users");
    plain.then_some(profile)
}

/// What the last scan found that can be cleaned, grouped for the screen. Errors: `no_scan`,
/// `stale` (a new scan started meanwhile), `rescan` (this tree was already cleaned),
/// `other_user` (the program runs as another account than the one signed in), `failed`.
#[tauri::command]
async fn cleanup_plan(app: AppHandle, scans: State<'_, Scans>) -> Result<CleanupOffer, String> {
    // As another account the profile and the Recycle Bin would be that account's, not the
    // person's at the screen.
    if !runs_as_signed_in_person() {
        return Err("other_user".into());
    }
    let generation = scans.generation.load(Ordering::SeqCst);
    if scans.cleaned.load(Ordering::SeqCst) == generation {
        return Err("rescan".into());
    }
    let last = last_scan(&scans)?;
    let (found, elsewhere) = {
        let last = Arc::clone(&last);
        tauri::async_runtime::spawn_blocking(move || {
            let personal = last.personal(&app).ok_or("failed")?;
            let tree = last.tree.read().map_err(|_| "failed")?;
            let base = last.place(&last.base);
            let mut found = plan(&tree, &base, now_seconds());
            // What the person called personal is never offered, even a cache or an installer.
            found.retain(|c| personal.theme_of(&c.path, c.is_folder).is_none());
            Ok::<_, &str>((found, elsewhere(&tree, &base)))
        })
        .await
        .map_err(|_| "failed".to_owned())??
    };
    let groups = summarize(&found, CLEANUP_SHOWN);
    let mut kept = scans.plan.lock().map_err(|_| "failed".to_owned())?;
    // Kept only if this is still the newest scan's tree.
    let current = scans.last.lock().map_err(|_| "failed".to_owned())?;
    let same_tree = current.as_ref().is_some_and(|now| Arc::ptr_eq(now, &last));
    if !same_tree || scans.generation.load(Ordering::SeqCst) != generation {
        *kept = None;
        return Err("stale".into());
    }
    let token = scans.plans.fetch_add(1, Ordering::SeqCst) + 1;
    *kept = Some(KeptPlan {
        token,
        generation,
        found: Arc::new(found),
    });
    Ok(CleanupOffer {
        generation: token,
        groups,
        elsewhere,
    })
}

/// How far a clean-up has got, for the window.
#[derive(Clone, serde::Serialize)]
struct CleanupProgress {
    done: usize,
    total: usize,
}

/// Sends the chosen items of the plan numbered `generation` to the Recycle Bin, one at a time, each
/// checked again first. Ids that are not in the plan are ignored and each id counts once. The plan
/// is used up: the next clean-up needs a new one. Sends `cleanup-progress` events while it runs, and
/// `cancel_cleanup` stops it. Errors: `no_plan` (none, or an older one),
/// `failed`.
#[tauri::command]
async fn recycle_items(
    app: AppHandle,
    scans: State<'_, Scans>,
    generation: u64,
    ids: Vec<usize>,
) -> Result<Outcome, String> {
    if !runs_as_signed_in_person() {
        return Err("other_user".into());
    }
    let found = {
        let mut kept = scans.plan.lock().map_err(|_| "failed".to_owned())?;
        match kept.take() {
            Some(plan) if plan.token == generation => {
                // Whatever comes of it, that tree's sizes are out of date now.
                scans.cleaned.store(plan.generation, Ordering::SeqCst);
                scans.stop_cleanup.store(false, Ordering::SeqCst);
                plan.found
            }
            other => {
                *kept = other;
                return Err("no_plan".into());
            }
        }
    };
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        forget_kept(&worker);
        let mut ids = ids;
        ids.sort_unstable();
        ids.dedup();
        let chosen: Vec<&Candidate> = ids.iter().filter_map(|&id| found.get(id)).collect();
        let profile = own_profile();
        let checks = Checks {
            on_fixed_drive: &is_fixed,
            profile: profile.as_deref(),
        };
        let total = chosen.len();
        let mut told: Option<Instant> = None;
        let mut outcome = recycle(
            &chosen,
            now_seconds(),
            &checks,
            send_to_recycle_bin,
            |done| {
                if told.is_none_or(|at| at.elapsed() >= PROGRESS_EVERY) {
                    told = Some(Instant::now());
                    // The window may be closing; a lost progress event does no harm.
                    let _ = worker.emit("cleanup-progress", CleanupProgress { done, total });
                }
                !worker.state::<Scans>().stop_cleanup.load(Ordering::SeqCst)
            },
        );
        outcome.at = remember(&worker, std::mem::take(&mut outcome.gone));
        outcome
    })
    .await
    .map_err(|_| "failed".to_owned())
}

/// Stops the running clean-up after the item it is on. What is in the Recycle Bin stays there.
#[tauri::command]
fn cancel_cleanup(scans: State<'_, Scans>) {
    scans.stop_cleanup.store(true, Ordering::SeqCst);
}

/// What the scanned folder holds after something in it went.
#[derive(serde::Serialize)]
struct Remaining {
    bytes: u64,
    in_cloud: u64,
    file_count: u64,
    folder_count: u64,
    categories: Vec<CategoryTotal>,
}

impl Remaining {
    fn of(tree: &FolderNode, base: &[String]) -> Self {
        Remaining {
            bytes: tree.bytes,
            in_cloud: tree.in_cloud,
            file_count: tree.file_count,
            folder_count: tree.folder_count,
            categories: category_totals(tree, base),
        }
    }
}

/// What came of moving one thing.
#[derive(serde::Serialize)]
struct EntryMoved {
    /// Its time in the history, by which it can be put back.
    at: Option<u64>,
    remaining: Remaining,
}

/// Sends one thing of the last scan, picked by hand, to the Recycle Bin: `name` in the folder at
/// `folders` from the scanned root down. The rules and the disk are asked again first. Takes it out
/// of the scan too, and says what remains. Something personal goes only when `reviewed`: the person has
/// said that they looked through it. Errors: a reason of [`Why`] (`changed`, `busy`, …), `personal`,
/// `no_scan`, `other_user`, `failed`.
#[tauri::command]
async fn recycle_entry(
    app: AppHandle,
    scans: State<'_, Scans>,
    folders: Vec<String>,
    name: String,
    reviewed: bool,
) -> Result<EntryMoved, String> {
    if !runs_as_signed_in_person() {
        return Err("other_user".into());
    }
    let last = last_scan(&scans)?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let picked = last.find(&folders, &name).ok_or(Why::Changed.code())?;
        if !last.may_go(&folders, &name) {
            return Err(Why::NotAllowed.code());
        }
        let personal = last.personal(&app).ok_or("failed")?;
        if !reviewed && personal.theme_of(&picked.path, picked.is_folder).is_some() {
            return Err("personal");
        }
        let checks = Checks {
            on_fixed_drive: &is_fixed,
            profile: last.profile.as_deref(),
        };
        forget_kept(&app);
        recycle_picked(&picked, last.began, &checks, send_to_recycle_bin).map_err(Why::code)?;
        let mut tree = last.tree.write().map_err(|_| "failed")?;
        let bytes = tree.remove(&folders, &name).unwrap_or(0);
        last.forget_personal();
        let gone = Gone {
            path: picked.path,
            bytes,
        };
        Ok(EntryMoved {
            at: remember(&app, vec![gone]),
            remaining: Remaining::of(&tree, &last.base),
        })
    })
    .await
    .map_err(|_| "failed".to_owned())?;
    // The plan on screen may hold what has just gone; the window asks for a new one.
    if result.is_ok()
        && let Ok(mut plan) = scans.plan.lock()
    {
        *plan = None;
    }
    result.map_err(str::to_owned)
}

/// How much of the equal files' search is done, in bytes, for the window.
#[derive(Clone, serde::Serialize)]
struct SearchProgress {
    done: u64,
    total: u64,
}

/// Looks for equal files in the last scan, reading those of the same size. Sends
/// `duplicates-progress` events; `cancel_duplicates` or a new scan stops it. Errors: `no_scan`,
/// `busy`, `stopped`, `failed`.
#[tauri::command]
async fn find_duplicates(app: AppHandle, scans: State<'_, Scans>) -> Result<Found, String> {
    let last = last_scan(&scans)?;
    let search = Arc::new(Search::default());
    {
        let mut running = scans.search.lock().map_err(|_| "failed".to_owned())?;
        if running.is_some() {
            return Err("busy".into());
        }
        *running = Some(Arc::clone(&search));
    }
    let done = Arc::new(AtomicBool::new(false));
    let _stop_ticker = StopFlag(Arc::clone(&done));
    {
        let (app, search) = (app.clone(), Arc::clone(&search));
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let (done, total) = search.progress();
                // The window may be closing; a lost progress event does no harm.
                let _ = app.emit("duplicates-progress", SearchProgress { done, total });
                std::thread::sleep(PROGRESS_EVERY);
            }
        });
    }
    let found = tauri::async_runtime::spawn_blocking(move || {
        let personal = last.personal(&app).ok_or("failed")?;
        let files = {
            let tree = last.tree.read().map_err(|_| "failed")?;
            SameSize::of(&tree, &last.place(&last.base))
        };
        let mut found = duplicates::find(files, &search).ok_or("stopped")?;
        duplicates::note_personal(&mut found.groups, &personal);
        let mut twins = last.twins.lock().map_err(|_| "failed")?;
        *twins = Arc::new(found.groups.clone());
        Ok(found)
    })
    .await
    .map_err(|_| "failed".to_owned());
    if let Ok(mut running) = scans.search.lock() {
        *running = None;
    }
    found?.map_err(str::to_owned)
}

/// Stops the running search for equal files, if there is one.
#[tauri::command]
fn cancel_duplicates(scans: State<'_, Scans>) {
    if let Ok(running) = scans.search.lock()
        && let Some(search) = running.as_ref()
    {
        search.stop();
    }
}

/// What came of moving several things, and what the scanned folder holds after it.
#[derive(serde::Serialize)]
struct SeveralMoved {
    outcome: Outcome,
    remaining: Remaining,
}

/// Sends the copies at `paths` to the Recycle Bin: only those the last search found, each checked
/// again, and never the last one of its group. Sends `cleanup-progress` events, and `cancel_cleanup`
/// stops it. Errors: `no_scan`, `other_user`, `failed`.
#[tauri::command]
async fn recycle_duplicates(
    app: AppHandle,
    scans: State<'_, Scans>,
    paths: Vec<String>,
) -> Result<SeveralMoved, String> {
    if !runs_as_signed_in_person() {
        return Err("other_user".into());
    }
    let last = last_scan(&scans)?;
    scans.stop_cleanup.store(false, Ordering::SeqCst);
    let moved = tauri::async_runtime::spawn_blocking(move || {
        let personal = last.personal(&app).ok_or("failed")?;
        let mut twins = last.twins.lock().map_err(|_| "failed")?.to_vec();
        // The person may have made more folders personal since the search.
        duplicates::note_personal(&mut twins, &personal);
        let checks = Checks {
            on_fixed_drive: &is_fixed,
            profile: last.profile.as_deref(),
        };
        forget_kept(&app);
        let total = paths.len();
        let chosen = paths.into_iter().collect();
        let mut outcome = recycle_copies(
            &twins,
            &chosen,
            last.began,
            &checks,
            send_to_recycle_bin,
            |done| {
                let _ = app.emit("cleanup-progress", CleanupProgress { done, total });
                !app.state::<Scans>().stop_cleanup.load(Ordering::SeqCst)
            },
        );
        let mut tree = last.tree.write().map_err(|_| "failed")?;
        let files = twins.iter().flat_map(|group| &group.files);
        for twin in files.filter(|twin| outcome.gone.iter().any(|g| g.path == twin.path)) {
            tree.remove(&twin.folders, &twin.name);
        }
        last.forget_personal();
        outcome.at = remember(&app, std::mem::take(&mut outcome.gone));
        Ok(SeveralMoved {
            outcome,
            remaining: Remaining::of(&tree, &last.base),
        })
    })
    .await
    .map_err(|_| "failed".to_owned())?;
    // The plan on screen may hold what has just gone; the window asks for a new one.
    if let Ok(mut plan) = scans.plan.lock() {
        *plan = None;
    }
    moved.map_err(str::to_owned)
}

/// One thing of the last scan, as the window names it.
#[derive(serde::Deserialize)]
struct Thing {
    /// Folder names from the scanned root down to its folder.
    folders: Vec<String>,
    name: String,
}

/// Sends several things of the last scan, marked by hand, to the Recycle Bin. The rules and the disk are
/// asked again for each; something personal stays, as it goes only through `recycle_entry`. Sends
/// `cleanup-progress` events, and `cancel_cleanup` stops it. Errors: `no_scan`, `other_user`, `failed`.
#[tauri::command]
async fn recycle_marked(
    app: AppHandle,
    scans: State<'_, Scans>,
    things: Vec<Thing>,
) -> Result<SeveralMoved, String> {
    if !runs_as_signed_in_person() {
        return Err("other_user".into());
    }
    let last = last_scan(&scans)?;
    scans.stop_cleanup.store(false, Ordering::SeqCst);
    let moved = tauri::async_runtime::spawn_blocking(move || {
        let personal = last.personal(&app).ok_or("failed")?;
        let find = |thing: &Thing| last.find(&thing.folders, &thing.name);
        // What the scan has no more is named too, and stays as changed.
        let missing = |thing: &Thing| Picked {
            path: last.path(&thing.folders, &thing.name),
            is_folder: false,
            bytes: 0,
        };
        let named = things
            .iter()
            .map(|thing| find(thing).unwrap_or_else(|| missing(thing)));
        let picked: Vec<Picked> = named.collect();
        let checks = Checks {
            on_fixed_drive: &is_fixed,
            profile: last.profile.as_deref(),
        };
        forget_kept(&app);
        let total = picked.len();
        let mut outcome = recycle_several(
            &picked,
            last.began,
            &checks,
            |index| {
                let (thing, picked) = (&things[index], &picked[index]);
                if find(thing).is_none() {
                    Err(Why::Changed)
                } else if !last.may_go(&thing.folders, &thing.name) {
                    Err(Why::NotAllowed)
                } else if personal.theme_of(&picked.path, picked.is_folder).is_some() {
                    Err(Why::Personal)
                } else {
                    Ok(())
                }
            },
            send_to_recycle_bin,
            |done| {
                // The window may be closing; a lost progress event does no harm.
                let _ = app.emit("cleanup-progress", CleanupProgress { done, total });
                !app.state::<Scans>().stop_cleanup.load(Ordering::SeqCst)
            },
        );
        let mut tree = last.tree.write().map_err(|_| "failed")?;
        for (thing, picked) in things.iter().zip(&picked) {
            if outcome.gone.iter().any(|g| g.path == picked.path) {
                tree.remove(&thing.folders, &thing.name);
            }
        }
        last.forget_personal();
        outcome.at = remember(&app, std::mem::take(&mut outcome.gone));
        Ok(SeveralMoved {
            outcome,
            remaining: Remaining::of(&tree, &last.base),
        })
    })
    .await
    .map_err(|_| "failed".to_owned())?;
    // The plan on screen may hold what has just gone; the window asks for a new one.
    if let Ok(mut plan) = scans.plan.lock() {
        *plan = None;
    }
    moved.map_err(str::to_owned)
}

/// The past clean-ups, and what the person said about personal folders.
const HISTORY: &str = "history.jsonl";
const PERSONAL: &str = "personal.jsonl";
const SIZES: &str = "sizes.jsonl";

/// Where the program keeps the file `name`: in `%LOCALAPPDATA%\ua.hikkarius.cleaner`.
fn data_file(app: &AppHandle, name: &str) -> Option<PathBuf> {
    Some(app.path().app_local_data_dir().ok()?.join(name))
}

/// Writes down what has just gone. The things are already in the Recycle Bin, so a history that
/// can't be written is no reason to tell the person the clean-up failed. Returns the record's time, by which
/// it can be put back.
fn remember(app: &AppHandle, gone: Vec<Gone>) -> Option<u64> {
    let record = Record::new(now_seconds(), gone)?;
    history::add(&data_file(app, HISTORY)?, &record).ok()?;
    Some(record.at)
}

/// How many things of each past clean-up are still in the Recycle Bin: its time and their number.
#[tauri::command]
async fn still_in_bin(app: AppHandle) -> Vec<(u64, u64)> {
    let file = data_file(&app, HISTORY);
    tauri::async_runtime::spawn_blocking(move || {
        let records = file.map(|file| history::full(&file)).unwrap_or_default();
        let bin = Bin::of(&records);
        records.iter().map(|r| (r.at, bin.count(r))).collect()
    })
    .await
    .unwrap_or_default()
}

/// Puts the things of the clean-up written down at `at` back from the Recycle Bin, never over anything.
/// The scan does not know them again until the next one. Errors: `other_user`, `failed`.
#[tauri::command]
async fn put_back(app: AppHandle, at: u64) -> Result<PutBack, String> {
    if !runs_as_signed_in_person() {
        return Err("other_user".into());
    }
    let file = data_file(&app, HISTORY).ok_or("failed")?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut records = history::full(&file);
        records.retain(|record| record.at == at);
        let bin = Bin::of(&records);
        let record = records.first().ok_or("failed")?;
        forget_kept(&app);
        Ok(put_back_from(record, &bin))
    })
    .await
    .map_err(|_| "failed".to_owned())?
}

/// Past clean-ups, newest first.
#[tauri::command]
async fn past_cleanups(app: AppHandle) -> Past {
    let file = data_file(&app, HISTORY);
    tauri::async_runtime::spawn_blocking(move || {
        file.map(|file| history::read(&file)).unwrap_or_default()
    })
    .await
    .unwrap_or_default()
}

/// Shows one thing of the last scan in Windows Explorer. `false` when it could not.
#[tauri::command]
async fn show_in_explorer(
    scans: State<'_, Scans>,
    folders: Vec<String>,
    name: String,
) -> Result<bool, String> {
    let last = last_scan(&scans)?;
    Ok(last
        .find(&folders, &name)
        .is_some_and(|picked| reveal(&picked.path)))
}

/// Opens a folder of the last scan in Windows Explorer. `false` when it could not.
#[tauri::command]
async fn open_folder(
    scans: State<'_, Scans>,
    folders: Vec<String>,
    name: String,
) -> Result<bool, String> {
    let last = last_scan(&scans)?;
    Ok(last
        .find(&folders, &name)
        .is_some_and(|picked| picked.is_folder && open(&picked.path)))
}

/// Whether the program opens files with this name: only what shows something, never a program.
#[tauri::command]
fn can_open(name: String) -> bool {
    is_for_looking(&name)
}

/// Opens a file of the last scan in the person's own program for it. `false` when it could not.
#[tauri::command]
async fn open_file(
    scans: State<'_, Scans>,
    folders: Vec<String>,
    name: String,
) -> Result<bool, String> {
    let last = last_scan(&scans)?;
    Ok(last
        .find(&folders, &name)
        .is_some_and(|picked| !picked.is_folder && is_for_looking(&name) && open(&picked.path)))
}

#[cfg(windows)]
use cleaner_core::pick::{open_there as open, reveal};

#[cfg(not(windows))]
fn reveal(_path: &str) -> bool {
    false
}

#[cfg(not(windows))]
fn open(_path: &str) -> bool {
    false
}

/// The personal folders of the last scan by theme. Errors: `no_scan`, `failed`.
#[tauri::command]
async fn personal_folders(
    app: AppHandle,
    scans: State<'_, Scans>,
) -> Result<Vec<personal::Group>, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || last.personal(&app).map(|p| p.groups()))
        .await
        .ok()
        .flatten()
        .ok_or_else(|| "failed".to_owned())
}

/// The theme of a thing of the last scan, if it is personal or holds something personal.
/// Errors: `no_scan`, `failed`.
#[tauri::command]
async fn personal_theme(
    app: AppHandle,
    scans: State<'_, Scans>,
    folders: Vec<String>,
    name: String,
) -> Result<Option<Theme>, String> {
    let last = last_scan(&scans)?;
    tauri::async_runtime::spawn_blocking(move || {
        let picked = last.find(&folders, &name)?;
        Some(
            last.personal(&app)?
                .theme_of(&picked.path, picked.is_folder),
        )
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| "failed".to_owned())
}

/// Puts a folder of the last scan into `theme`, or takes it out of the personal ones.
/// Errors: `no_scan`, `failed`.
#[tauri::command]
async fn set_personal(
    app: AppHandle,
    scans: State<'_, Scans>,
    folders: Vec<String>,
    name: String,
    theme: Option<Theme>,
) -> Result<(), String> {
    let last = last_scan(&scans)?;
    let picked = last.find(&folders, &name).filter(|p| p.is_folder);
    let file = data_file(&app, PERSONAL);
    let (Some(picked), Some(file)) = (picked, file) else {
        return Err("failed".into());
    };
    Choices::add(&file, &picked.path, theme).map_err(|_| "failed".to_owned())?;
    last.forget_personal();
    Ok(())
}

/// Adds a folder of the last scan to the personal ones and says which theme it got: `folders` from the
/// scanned root down to it. Errors: `no_scan`, `not_yours`, `failed`.
#[tauri::command]
async fn add_personal(
    app: AppHandle,
    scans: State<'_, Scans>,
    folders: Vec<String>,
) -> Result<Theme, String> {
    let last = last_scan(&scans)?;
    let theme = {
        let tree = last.tree.read().map_err(|_| "failed".to_owned())?;
        personal::theme_for(&tree, &last.place(&last.base), &folders)
    };
    let theme = theme.ok_or_else(|| "not_yours".to_owned())?;
    let (name, up) = folders.split_last().ok_or_else(|| "not_yours".to_owned())?;
    set_personal(app, scans, up.to_vec(), name.clone(), Some(theme)).await?;
    Ok(theme)
}

/// Lets the person choose a folder in Windows' own window: its names from the scanned root down, or
/// `None` when they closed it. Errors: `no_scan`, `elsewhere` (not in the last scan), `failed`.
#[tauri::command]
async fn choose_folder(
    window: tauri::WebviewWindow,
    scans: State<'_, Scans>,
) -> Result<Option<Vec<String>>, String> {
    let last = last_scan(&scans)?;
    let dialog = window.dialog().file().set_parent(&window);
    let chosen = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|_| "failed".to_owned())?;
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    let path = chosen.into_path().map_err(|_| "elsewhere".to_owned())?;
    let path = path.to_string_lossy();
    let below = below_drive(&path);
    let tree = last.tree.read().map_err(|_| "failed".to_owned())?;
    let folders = below.strip_prefix(last.base.as_slice());
    let here = drive_of(&path).eq_ignore_ascii_case(&last.drive);
    let known = folders.filter(|f| here && find_folder(&tree, f).is_some());
    known
        .map(|f| Some(f.to_vec()))
        .ok_or_else(|| "elsewhere".into())
}

/// Asks Windows how much old updates take. Needs administrator rights and up to a few minutes.
#[tauri::command]
async fn look_at_leftovers() -> Result<Store, Failure> {
    tauri::async_runtime::spawn_blocking(windows_store::look)
        .await
        .map_err(|_| Failure::Failed)?
}

/// Lets Windows clean up after its updates and looks again. Sends the percent done as
/// `leftovers-progress` events. It can't be stopped: Windows should finish what it began.
#[tauri::command]
async fn clean_leftovers(app: AppHandle) -> Result<Store, Failure> {
    tauri::async_runtime::spawn_blocking(move || {
        forget_kept(&app);
        windows_store::clean(&mut |percent| {
            let _ = app.emit("leftovers-progress", percent);
        })?;
        windows_store::look()
    })
    .await
    .map_err(|_| Failure::Failed)?
}

#[cfg(windows)]
use cleaner_core::leftovers as windows_store;

/// Outside Windows there is no component store.
#[cfg(not(windows))]
mod windows_store {
    use super::{Failure, Store};

    pub fn look() -> Result<Store, Failure> {
        Err(Failure::Failed)
    }

    pub fn clean(_heard: &mut dyn FnMut(f64)) -> Result<(), Failure> {
        Err(Failure::Failed)
    }
}

/// Opens Windows' own page on freeing space.
#[tauri::command]
fn open_storage_settings() -> bool {
    #[cfg(windows)]
    {
        cleaner_core::clean::open_storage_settings()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Opens the Recycle Bin in Windows. The program itself never empties it.
#[tauri::command]
async fn open_recycle_bin() -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(cleaner_core::clean::open_recycle_bin)
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn send_to_recycle_bin(path: &Path) -> Result<(), Why> {
    cleaner_core::clean::to_recycle_bin(path)
}

/// Outside Windows there is no Recycle Bin, so nothing is ever deleted.
#[cfg(not(windows))]
fn send_to_recycle_bin(_path: &Path) -> Result<(), Why> {
    Err(Why::NoRoom)
}

/// Looking for a new version must not hold up the start for long, for example on a poor connection.
const UPDATE_CHECK_LIMIT: Duration = Duration::from_secs(4);
const UPDATE_DOWNLOAD_LIMIT: Duration = Duration::from_secs(180);

/// The new version found at start, kept until it is installed.
#[derive(Default)]
struct FoundUpdate(Mutex<Option<Update>>);

/// The number of a newer published version, if there is one. Never for another account than the one
/// signed in: the installer would put the program into that account's profile.
#[tauri::command]
async fn find_update(app: AppHandle, found: State<'_, FoundUpdate>) -> Result<Option<String>, ()> {
    if !runs_as_signed_in_person() {
        return Ok(None);
    }
    // No connection or no published version yet is no reason to trouble the person.
    let Ok(updater) = app.updater_builder().timeout(UPDATE_CHECK_LIMIT).build() else {
        return Ok(None);
    };
    let update = updater.check().await.ok().flatten();
    let version = update.as_ref().map(|u| u.version.clone());
    if let Ok(mut kept) = found.0.lock() {
        *kept = update;
    }
    Ok(version)
}

/// Downloads the found version, checks its signature and starts its installer, which closes this
/// program and opens the new one. So it only returns when that failed: `failed`.
#[tauri::command]
async fn install_update(found: State<'_, FoundUpdate>) -> Result<(), String> {
    let kept = found.0.lock().map_err(|_| "failed".to_owned())?.clone();
    let mut update = kept.ok_or_else(|| "failed".to_owned())?;
    update.timeout = Some(UPDATE_DOWNLOAD_LIMIT);
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|_| "failed".to_owned())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Scans::default())
        .manage(FoundUpdate::default())
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_drives,
            start_scan,
            cancel_scan,
            fast_mode,
            open_kept_scan,
            asked_to_scan,
            restart_as_admin,
            folder_entries,
            cleanup_plan,
            recycle_items,
            cancel_cleanup,
            open_recycle_bin,
            recycle_entry,
            recycle_marked,
            show_in_explorer,
            open_folder,
            old_things,
            installed_programs,
            open_remover,
            crowded_folders,
            what_changed,
            personal_folders,
            personal_theme,
            set_personal,
            add_personal,
            choose_folder,
            past_cleanups,
            still_in_bin,
            put_back,
            can_open,
            open_file,
            look_at_leftovers,
            clean_leftovers,
            open_storage_settings,
            find_duplicates,
            cancel_duplicates,
            recycle_duplicates,
            find_update,
            install_update,
            biggest_files
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
