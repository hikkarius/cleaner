//! The core of the disk cleaner: everything that decides about files lives here,
//! apart from the window, so it can be tested on its own.

use serde::Serialize;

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
    fn version_comes_from_the_build() {
        assert_eq!(app_info().version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn name_is_ukrainian() {
        assert_eq!(app_info().name, "Чистильник");
    }

    #[test]
    fn serializes_for_the_window() {
        let json = serde_json::to_value(app_info()).expect("serializes");
        assert_eq!(json["name"], "Чистильник");
        assert!(json["version"].is_string());
    }
}
