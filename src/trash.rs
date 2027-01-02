//! Move files to the OS trash / recycle bin.

use std::io;
use std::path::Path;

#[cfg(target_os = "linux")]
pub fn trash(path: &Path) -> io::Result<()> {
    use std::fs;
    use std::os::unix::fs::MetadataExt;

    let abs = std::path::absolute(path)?;
    let parent = abs.parent().unwrap_or(Path::new("/"));
    let dev = fs::metadata(parent)?.dev();

    let home_trash = home_trash_dir();
    fs::create_dir_all(home_trash.join("files"))?;
    fs::create_dir_all(home_trash.join("info"))?;
    let home_dev = fs::metadata(&home_trash)?.dev();

    let trash_root = if dev == home_dev {
        home_trash
    } else if let Some(top) = filesystem_top_dir(&abs) {
        let uid = current_uid();
        let shared = top.join(".Trash");
        let shared_ok = fs::symlink_metadata(&shared)
            .map(|m| m.file_type().is_dir() && (m.mode() & 0o1000) != 0)
            .unwrap_or(false);
        let user_shared = shared.join(uid.to_string());
        let user_shared_ok = shared_ok
            && fs::symlink_metadata(&user_shared)
                .map(|m| m.file_type().is_dir() && m.uid() == uid)
                .unwrap_or(false);
        if user_shared_ok {
            user_shared
        } else {
            let fallback = top.join(format!(".Trash-{}", uid));
            fs::create_dir_all(&fallback)?;
            fallback
        }
    } else {
        home_trash
    };

    trash_into(&trash_root, &abs)
}

#[cfg(target_os = "linux")]
fn home_trash_dir() -> std::path::PathBuf {
    use std::path::PathBuf;
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        let p = PathBuf::from(xdg);
        if p.is_absolute() {
            return p.join("Trash");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/share/Trash");
    }
    directories::BaseDirs::new()
        .map(|d| d.data_dir().join("Trash"))
        .unwrap_or_else(|| PathBuf::from(".local/share/Trash"))
}

/// Device / mount point containing `path`.
#[cfg(target_os = "linux")]
fn filesystem_top_dir(path: &Path) -> Option<std::path::PathBuf> {
    use std::fs;
    use std::os::unix::fs::MetadataExt;

    let mut cur = path.parent()?.to_path_buf();
    let dev = fs::metadata(&cur).ok()?.dev();
    loop {
        let Some(parent) = cur.parent() else {
            return Some(cur);
        };
        if fs::metadata(parent).map(|m| m.dev() == dev).unwrap_or(false) {
            cur = parent.to_path_buf();
        } else {
            return Some(cur);
        }
    }
}

#[cfg(target_os = "linux")]
fn current_uid() -> u32 {
    use std::fs;
    use std::os::unix::fs::MetadataExt;

    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                if let Some(ok) = rest.split_whitespace().next().and_then(|s| s.parse().ok()) {
                    return ok;
                }
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        if let Ok(m) = fs::metadata(home) {
            return m.uid();
        }
    }
    0
}

/// Percent-encode a path for the `Path=` field of a `.trashinfo` file.
#[cfg(target_os = "linux")]
fn percent_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let keep = matches!(b, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/');
        if keep {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

#[cfg(target_os = "linux")]
fn path_absent(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err()
}

#[cfg(target_os = "linux")]
fn trash_into(trash_root: &Path, abs: &Path) -> io::Result<()> {
    use std::ffi::OsString;
    use std::fs;
    use std::io::Write;
    use std::os::unix::ffi::OsStrExt;

    let files_dir = trash_root.join("files");
    let info_dir = trash_root.join("info");
    fs::create_dir_all(&files_dir)?;
    fs::create_dir_all(&info_dir)?;

    let file_name = abs
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?
        .to_os_string();

    let mut n = 0u64;
    let (info_path, files_path) = loop {
        let mut candidate: OsString = file_name.clone();
        if n > 0 {
            candidate.push(format!(".{}", n));
        }
        let mut info_name = candidate.clone();
        info_name.push(".trashinfo");
        let files_path = files_dir.join(&candidate);
        let info_path = info_dir.join(&info_name);
        if path_absent(&files_path) && path_absent(&info_path) {
            break (info_path, files_path);
        }
        n += 1;
    };

    let mut content = String::from("[Trash Info]\nPath=");
    content.push_str(&percent_encode(abs.as_os_str().as_bytes()));
    content.push_str("\nDeletionDate=");
    content.push_str(&chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
    content.push('\n');

    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&info_path)?;
        f.write_all(content.as_bytes())?;
    }

    match fs::rename(abs, &files_path) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(18) => {
            // Cross-device link: fall back to copying then removing the source.
            match fs::copy(abs, &files_path) {
                Ok(_) => {
                    if let Err(e) = fs::remove_file(abs) {
                        let _ = fs::remove_file(&files_path);
                        let _ = fs::remove_file(&info_path);
                        return Err(e);
                    }
                    Ok(())
                }
                Err(e) => {
                    let _ = fs::remove_file(&files_path);
                    let _ = fs::remove_file(&info_path);
                    Err(e)
                }
            }
        }
        Err(e) => {
            let _ = fs::remove_file(&info_path);
            Err(e)
        }
    }
}

#[cfg(target_os = "windows")]
pub fn trash(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct ShFileOpStructW {
        hwnd: *mut core::ffi::c_void,
        w_func: u32,
        p_from: *const u16,
        p_to: *const u16,
        f_flags: u16,
        f_any_operations_aborted: i32,
        h_name_mappings: *mut core::ffi::c_void,
        lpsz_progress_title: *const u16,
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SHFileOperationW(lp_file_op: *mut ShFileOpStructW) -> i32;
    }

    const FO_DELETE: u32 = 3;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;

    let abs = std::path::absolute(path)?;
    let mut from: Vec<u16> = abs.as_os_str().encode_wide().collect();
    from.push(0);
    from.push(0);

    let mut op = ShFileOpStructW {
        hwnd: std::ptr::null_mut(),
        w_func: FO_DELETE,
        p_from: from.as_ptr(),
        p_to: std::ptr::null(),
        f_flags: FOF_SILENT | FOF_NOCONFIRMATION | FOF_ALLOWUNDO | FOF_NOERRORUI,
        f_any_operations_aborted: 0,
        h_name_mappings: std::ptr::null_mut(),
        lpsz_progress_title: std::ptr::null(),
    };
    let res = unsafe { SHFileOperationW(&mut op) };
    if res != 0 {
        return Err(io::Error::from_raw_os_error(res));
    }
    if op.f_any_operations_aborted != 0 {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "file operation aborted",
        ));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn trash(path: &Path) -> io::Result<()> {
    use std::ffi::OsString;
    use std::fs;

    let abs = std::path::absolute(path)?;
    let trash_dir = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join(".Trash");
    fs::create_dir_all(&trash_dir)?;
    let file_name = abs
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?
        .to_os_string();
    let mut n = 0u64;
    let dest = loop {
        let mut candidate: OsString = file_name.clone();
        if n > 0 {
            candidate.push(format!(".{}", n));
        }
        let p = trash_dir.join(&candidate);
        if fs::symlink_metadata(&p).is_err() {
            break p;
        }
        n += 1;
    };
    fs::rename(abs, dest)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn trash(_path: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "moving to trash is not supported on this platform",
    ))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn percent_encoding_keeps_slashes_and_encodes_specials() {
        assert_eq!(
            percent_encode(b"/home/me/a b#1.jpg"),
            "/home/me/a%20b%231.jpg"
        );
        assert_eq!(percent_encode(b"a/b-c_d.e~f"), "a/b-c_d.e~f");
    }

    #[test]
    fn trash_into_moves_file_and_writes_trashinfo() {
        let base = std::env::temp_dir().join(format!(
            "gridview_trash_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let src_dir = base.join("src");
        let trash_root = base.join("trash");
        fs::create_dir_all(&src_dir).unwrap();
        let src = src_dir.join("photo one.jpg");
        fs::write(&src, b"hello").unwrap();
        let abs = std::path::absolute(&src).unwrap();

        trash_into(&trash_root, &abs).unwrap();
        assert!(!src.exists());
        assert_eq!(
            fs::read(trash_root.join("files/photo one.jpg")).unwrap(),
            b"hello"
        );
        let info = fs::read_to_string(trash_root.join("info/photo one.jpg.trashinfo")).unwrap();
        assert!(info.starts_with("[Trash Info]\nPath="));
        assert!(info.contains("photo%20one.jpg"));
        assert!(info.contains("\nDeletionDate="));

        // Name collision gets a suffix instead of overwriting.
        let src2 = src_dir.join("photo one.jpg");
        fs::write(&src2, b"second").unwrap();
        let abs2 = std::path::absolute(&src2).unwrap();
        trash_into(&trash_root, &abs2).unwrap();
        assert_eq!(
            fs::read(trash_root.join("files/photo one.jpg.1")).unwrap(),
            b"second"
        );
        assert!(trash_root.join("info/photo one.jpg.1.trashinfo").exists());

        let _ = fs::remove_dir_all(&base);
    }
}
