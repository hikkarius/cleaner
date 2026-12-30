//! The core of the disk cleaner: everything that decides about files lives here,
//! apart from the window, so it can be tested on its own.

use serde::Serialize;

pub mod categories;
pub mod changes;
pub mod classify;
pub mod clean;
pub mod crowded;
pub mod drives;
pub mod duplicates;
pub mod elevation;
pub mod fast_scan;
mod guess;
pub mod history;
pub mod in_use;
pub mod kept;
pub mod leftovers;
pub mod opened;
pub mod personal;
pub mod pick;
pub mod programs;
pub mod put_back;
#[cfg(windows)]
mod registry;
pub mod scan;
pub mod stale;

/// What the window shows about the program itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
}

/// The program's name and version, taken from the build.
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "Чистильник",
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_is_ukrainian() {
        assert_eq!(app_info().name, "Чистильник");
    }

    #[test]
    fn serializes_for_the_window() {
        let json = serde_json::to_value(app_info()).expect("serializes");
        assert_eq!(json["name"], "Чистильник");
        assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
    }
}
