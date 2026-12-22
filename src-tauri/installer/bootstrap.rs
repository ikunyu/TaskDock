#![windows_subsystem = "windows"]

use std::env;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::windows::{ffi::OsStringExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::time::{SystemTime, UNIX_EPOCH};

const INSTALLER: &[u8] = include_bytes!(env!("TASKDOCK_NSIS_PAYLOAD"));

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCommandLineW() -> *const u16;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(
        owner: *mut core::ffi::c_void,
        text: *const u16,
        title: *const u16,
        flags: u32,
    ) -> i32;
}

struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        // Only remove files we created. NSIS is responsible for its own files.
        let _ = fs::remove_file(self.0.join("TaskDock-NSIS.exe"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn stage_under(root: &Path) -> io::Result<Staging> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "临时目录不存在"));
    }
    // Keep the path short enough for the NSIS and WebView2 children.
    if root.as_os_str().len() > 180 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "临时目录路径过长",
        ));
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    // Keep TEMP usable for programs started by the installer after we exit.
    let temp = root.join("TaskDock-Installer-Temp");
    fs::create_dir_all(&temp)?;
    let probe = temp.join(format!("probe-{}-{stamp:x}.tmp", process::id()));
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)?;
        let written = file.write_all(b"TaskDock");
        drop(file);
        let removed = fs::remove_file(&probe);
        written?;
        removed?;
    }
    let path = temp.join(format!("td-{}-{stamp:x}", process::id()));
    fs::create_dir(&path)?;
    let stage = Staging(path);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(stage.0.join("TaskDock-NSIS.exe"))?;
    file.write_all(INSTALLER)?;
    file.sync_all()?;
    Ok(stage)
}

fn staging() -> io::Result<Staging> {
    // Prefer the writable per-user location independent of the inherited TMP/TEMP.
    let mut candidates: Vec<PathBuf> = ["LOCALAPPDATA", "USERPROFILE"]
        .into_iter()
        .filter_map(env::var_os)
        .map(PathBuf::from)
        .collect();
    candidates.push(env::temp_dir());
    let mut errors = Vec::new();
    for path in candidates {
        match stage_under(&path) {
            Ok(staged) => return Ok(staged),
            Err(error) => errors.push(format!("{}：{error}", path.display())),
        }
    }
    Err(io::Error::other(errors.join("\n")))
}

fn installer_parameters() -> OsString {
    // Preserve the exact UTF-16 command tail. NSIS requires the final /D= path
    // to be unquoted, even if it contains spaces. Requoting args would break it.
    unsafe {
        let start = GetCommandLineW();
        let mut length = 0;
        while *start.add(length) != 0 {
            length += 1;
        }
        let command = std::slice::from_raw_parts(start, length);
        let whitespace = |c| matches!(c, 9 | 32);
        let mut rest = command;
        while rest.first().copied().is_some_and(whitespace) {
            rest = &rest[1..];
        }
        if rest.first() == Some(&34) {
            rest = &rest[1..];
            let end = rest.iter().position(|c| *c == 34).unwrap_or(rest.len());
            rest = &rest[(end + 1).min(rest.len())..];
        } else {
            let end = rest
                .iter()
                .position(|c| whitespace(*c))
                .unwrap_or(rest.len());
            rest = &rest[end..];
        }
        while rest.first().copied().is_some_and(whitespace) {
            rest = &rest[1..];
        }
        OsString::from_wide(rest)
    }
}

fn run() -> io::Result<i32> {
    let parameters = installer_parameters();
    let staged = staging()?;
    if parameters == "--check-bootstrap" {
        // Packaging check only: validate extraction without launching NSIS.
        let extracted = fs::read(staged.0.join("TaskDock-NSIS.exe"))?;
        return Ok(if extracted == INSTALLER { 0 } else { 2 });
    }
    let mut child = Command::new(staged.0.join("TaskDock-NSIS.exe"));
    let temp = staged
        .0
        .parent()
        .ok_or_else(|| io::Error::other("无法确定安装临时目录"))?;
    child.env("TMP", temp).env("TEMP", temp);
    if !parameters.is_empty() {
        child.raw_arg(parameters);
    }
    Ok(child.status()?.code().unwrap_or(1))
}

fn main() {
    match run() {
        Ok(code) => process::exit(code),
        Err(error) => {
            let text: Vec<_> = format!("TaskDock 无法准备安装文件。\n\n{error}")
                .encode_utf16()
                .chain([0])
                .collect();
            let title: Vec<_> = "TaskDock 安装".encode_utf16().chain([0]).collect();
            unsafe {
                MessageBoxW(core::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10);
            }
            process::exit(1);
        }
    }
}
