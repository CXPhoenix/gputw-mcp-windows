//! Checks where an in-app update would write, and whether its installer survives the client.
//!
//! `update_spike report <label> <folder>` writes `<folder>\<label>.json` with this process's
//! package, its job, where a new file under Local AppData really lands, and what a suspended
//! breakaway child gets. It also starts that child as `child <label>-breakaway <folder>`.
//! `child` writes the same report without starting another process.
//! `look <label> <folder>` writes which file and registry markers of `<label>` it can see.
//! `inspect <pid>...` prints the package and job of running processes.
//! Without arguments it writes `no-arguments.json` next to itself, like `child`.
//! `clean` removes every marker this process can see.
//!
//! Markers: `%LOCALAPPDATA%\GPUtw-MCP-spike\<label>.txt` and `HKCU\Software\GPUtw-MCP-Spike`.

use serde_json::{json, Value};
use std::env;
use std::ffi::c_void;
use std::fs;
use std::io;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;

#[link(name = "kernel32")]
extern "system" {
    fn GetPackageFullName(process: HANDLE, length: *mut u32, name: *mut u16) -> i32;
    fn GetFinalPathNameByHandleW(file: HANDLE, path: *mut u16, size: u32, flags: u32) -> u32;
}

const FOLDER: &str = "GPUtw-MCP-spike";
const KEY: &str = r"Software\GPUtw-MCP-Spike";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn package(process: HANDLE) -> Value {
    let mut name = [0u16; 512];
    let mut length = name.len() as u32;
    match unsafe { GetPackageFullName(process, &mut length, name.as_mut_ptr()) } {
        0 => json!(String::from_utf16_lossy(&name[..length as usize - 1])),
        15700 => Value::Null, // APPMODEL_ERROR_NO_PACKAGE
        error => json!({ "error": error }),
    }
}

fn in_job(process: HANDLE) -> Value {
    let mut result = 0;
    if unsafe { IsProcessInJob(process, null_mut(), &mut result) } == 0 {
        return json!({ "error": io::Error::last_os_error().to_string() });
    }
    json!(result != 0)
}

/// Limits of this process's innermost job.
fn job_limits() -> Value {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    let read = unsafe {
        QueryInformationJobObject(
            null_mut(),
            JobObjectExtendedLimitInformation,
            (&raw mut limits).cast::<c_void>(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            null_mut(),
        )
    };
    if read == 0 {
        return Value::Null;
    }
    let flags = limits.BasicLimitInformation.LimitFlags;
    json!({
        "killOnClose": flags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE != 0,
        "breakawayOk": flags & JOB_OBJECT_LIMIT_BREAKAWAY_OK != 0,
        "silentBreakawayOk": flags & JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK != 0,
    })
}

fn marker(label: &str) -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join(FOLDER)
        .join(format!("{label}.txt"))
}

fn write_file(label: &str) -> io::Result<String> {
    let path = marker(label);
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&path, label)?;
    let file = fs::File::open(&path)?;
    let mut real = [0u16; 1024];
    let length = unsafe {
        GetFinalPathNameByHandleW(file.as_raw_handle().cast(), real.as_mut_ptr(), 1024, 0)
    };
    Ok(String::from_utf16_lossy(&real[..length as usize]))
}

fn write_registry(label: &str) -> u32 {
    let value = 1u32;
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(KEY).as_ptr(),
            wide(label).as_ptr(),
            REG_DWORD,
            (&raw const value).cast(),
            4,
        )
    }
}

fn sees_registry(label: &str) -> bool {
    let (mut value, mut size) = (0u32, 4u32);
    0 == unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(KEY).as_ptr(),
            wide(label).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    }
}

/// Starts a suspended child outside the job, without a fallback, and describes it.
fn breakaway(label: &str, folder: &Path) -> Value {
    let exe = env::current_exe().unwrap();
    let application: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    let mut command = wide(&format!(
        "\"{}\" child {label}-breakaway \"{}\"",
        exe.display(),
        folder.display()
    ));
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    let created = unsafe {
        CreateProcessW(
            application.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_SUSPENDED | CREATE_BREAKAWAY_FROM_JOB | CREATE_NO_WINDOW,
            null(),
            null(),
            &startup,
            &mut process,
        )
    };
    if created == 0 {
        return json!({ "error": io::Error::last_os_error().raw_os_error() });
    }
    let result = json!({ "inJob": in_job(process.hProcess), "package": package(process.hProcess) });
    unsafe {
        ResumeThread(process.hThread);
        WaitForSingleObject(process.hProcess, 10_000);
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    result
}

fn describe(label: &str) -> Value {
    let own = unsafe { GetCurrentProcess() };
    json!({
        "label": label,
        "package": package(own),
        "inJob": in_job(own),
        "job": job_limits(),
        "file": write_file(label).unwrap_or_else(|error| format!("error: {error}")),
        "registry": write_registry(label),
    })
}

pub fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let save = |folder: &str, name: String, value: Value| {
        fs::write(Path::new(folder).join(name), format!("{value:#}\n")).unwrap();
    };
    match arguments[..] {
        ["report", label, folder] => {
            let mut report = describe(label);
            report["breakaway"] = breakaway(label, Path::new(folder));
            save(folder, format!("{label}.json"), report);
        }
        ["child", label, folder] => save(folder, format!("{label}.json"), describe(label)),
        ["look", label, folder] => save(
            folder,
            format!("{label}.look.json"),
            json!({
                "package": package(unsafe { GetCurrentProcess() }),
                "file": marker(label).is_file(),
                "registry": sees_registry(label),
            }),
        ),
        ["inspect", ref ids @ ..] => {
            for id in ids {
                let id: u32 = id.parse().unwrap();
                let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
                if process.is_null() {
                    println!("{}", json!({ "pid": id, "error": "cannot open" }));
                    continue;
                }
                println!(
                    "{}",
                    json!({ "pid": id, "package": package(process), "inJob": in_job(process) })
                );
                unsafe { CloseHandle(process) };
            }
        }
        // `explorer.exe <program>` cannot pass arguments.
        [] => {
            let folder = env::current_exe().unwrap().with_file_name("");
            save(
                folder.to_str().unwrap(),
                "no-arguments.json".into(),
                describe("no-arguments"),
            );
        }
        ["clean"] => {
            let _ = fs::remove_dir_all(marker("x").parent().unwrap());
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(KEY).as_ptr()) };
        }
        _ => {
            eprintln!(
                "Usage: update_spike report|child|look <label> <folder> | inspect <pid>... | clean"
            );
            std::process::exit(2);
        }
    }
}
