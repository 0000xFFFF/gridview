use crate::globals::{DateGran, GroupMode, SortOrder};

use std::path::PathBuf;

pub struct AppConfig {
    pub root: PathBuf,
    /// Single file mode: open this file in the viewer right away, no folder scan yet.
    pub single_file: Option<PathBuf>,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub columns: usize,
    pub group_mode: GroupMode,
    pub gran: DateGran,
    pub sort_order: SortOrder,
    pub compact: bool,
}
