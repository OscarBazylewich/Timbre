//! Starts the test build on a Windows desktop of its own and reads its report. A desktop made by CreateDesktop is
//! never shown (nothing calls SwitchDesktop), so no window, menu or focus change of the test build can reach the
//! owner's screen, keyboard or mouse. The test build and everything it starts (the web view's browser processes)
//! are in a job object that ends them all when the run is over.

use std::path::PathBuf;
use std::time::Instant;

use serde_json::Value;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::Win32::System::StationsAndDesktops::{CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess,
    PROCESS_INFORMATION, ResumeThread, STARTUPINFOW, WaitForSingleObject,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

const EXE: &str = env!("CARGO_BIN_EXE_s2-webview2");
// (GENERIC_ALL: the test build makes its windows and gets its input there as on any desktop)
const DESKTOP_ALL: u32 = 0x1000_0000;

/// The folder of one case's run: S2_SCRATCH if set, else the user's TEMP. Kept between runs and reused (the web
/// view's data folder starts faster warm), so runs leave no new folders behind.
pub fn folder(case: &str) -> PathBuf {
    let base =
        std::env::var_os("S2_SCRATCH").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("aeq-s2-spike"));
    base.join(case)
}

pub struct Run {
    pub report: Value,
    pub exit_code: u32,
    pub seconds: f64,
}

/// One run of the test build with `case` (and Chromium switches for its browser, if any).
pub fn run(case: &str, browser_args: Option<&str>) -> Run {
    let dir = folder(case);
    std::fs::create_dir_all(&dir).expect("the run's folder");
    let report = dir.join("report.json");
    // (the report must be this run's: the test build writes this number into it)
    let run_id = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    );
    let name = format!("aeq-s2-{}-{case}", std::process::id());
    let desk = unsafe {
        CreateDesktopW(&HSTRING::from(name.as_str()), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), DESKTOP_ALL, None)
    }
    .expect("a desktop of its own for the test build");
    let mut desktop: Vec<u16> = format!("WinSta0\\{name}").encode_utf16().chain([0]).collect();
    let si = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        lpDesktop: PWSTR(desktop.as_mut_ptr()),
        ..Default::default()
    };
    // (the test build gets this process's variables less any WEBVIEW2_* one, which would change its browser)
    let mut vars: Vec<(String, String)> =
        std::env::vars().filter(|(k, _)| !k.to_uppercase().starts_with("WEBVIEW2_")).collect();
    vars.push(("S2_REPORT".into(), report.display().to_string()));
    vars.push(("S2_WORK".into(), dir.display().to_string()));
    vars.push(("S2_CASE".into(), case.into()));
    vars.push(("S2_RUN_ID".into(), run_id.clone()));
    if let Some(a) = browser_args {
        vars.push(("S2_BROWSER_ARGS".into(), a.into()));
    }
    let mut block: Vec<u16> = Vec::new();
    for (k, v) in vars {
        block.extend(format!("{k}={v}").encode_utf16());
        block.push(0);
    }
    block.push(0);
    let mut command: Vec<u16> = format!("\"{EXE}\"").encode_utf16().chain([0]).collect();
    let mut pi = PROCESS_INFORMATION::default();
    let start = Instant::now();
    unsafe {
        CreateProcessW(
            &HSTRING::from(EXE),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
            Some(block.as_ptr().cast()),
            PCWSTR::null(),
            &si,
            &mut pi,
        )
    }
    .expect("the test build starts");
    let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.expect("a job object");
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as *const _,
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .expect("the job ends its processes");
        AssignProcessToJobObject(job, pi.hProcess).expect("the test build in the job");
        ResumeThread(pi.hThread);
    }
    let finished = unsafe { WaitForSingleObject(pi.hProcess, 120_000) } == WAIT_OBJECT_0;
    let seconds = start.elapsed().as_secs_f64();
    let mut code = u32::MAX;
    if finished {
        let _ = unsafe { GetExitCodeProcess(pi.hProcess, &mut code) };
    }
    close(pi.hThread);
    close(pi.hProcess);
    // (ends the test build if it is still running, and the web view's processes that outlive it)
    close(job);
    let _ = unsafe { CloseDesktop(desk) };
    let text = std::fs::read_to_string(&report).unwrap_or_default();
    let report: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let report = if report["run_id"] == Value::String(run_id) { report } else { Value::Null };
    Run { report, exit_code: code, seconds }
}

fn close(h: HANDLE) {
    let _ = unsafe { CloseHandle(h) };
}
