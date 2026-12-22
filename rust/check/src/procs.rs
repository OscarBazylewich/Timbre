//! Starting programs so that nothing they start outlives them. Each program the runner starts goes in a Windows job
//! object of its own before it runs a single instruction (made suspended, put in the job, then let go), and a job
//! ends everything in it when it is closed (JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE): a part that runs past --timeout is
//! ended with every process its tests started, and one its tests left running is ended when the part ends. The
//! runner puts itself in a job too, so a runner that is ended (Ctrl+C, a closed window) leaves nothing running.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::{ChildExt, CommandExt};
use std::process::{Child, Command, Stdio};

type Handle = *mut c_void;

const CREATE_SUSPENDED: u32 = 0x0000_0004;
/// No console window of its own, whatever started the runner (a program started from a window would get one).
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const KILL_ON_JOB_CLOSE: u32 = 0x2000;
const EXTENDED_LIMIT_INFORMATION: i32 = 9;
const BASIC_ACCOUNTING_INFORMATION: i32 = 1;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const STILL_ACTIVE: u32 = 259;

// (Windows' own structures, field for field: JOBOBJECT_BASIC_LIMIT_INFORMATION, IO_COUNTERS,
// JOBOBJECT_EXTENDED_LIMIT_INFORMATION and JOBOBJECT_BASIC_ACCOUNTING_INFORMATION)
#[repr(C)]
#[derive(Default)]
struct BasicLimits {
    per_process_user_time: i64,
    per_job_user_time: i64,
    flags: u32,
    minimum_working_set: usize,
    maximum_working_set: usize,
    active_process_limit: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

#[repr(C)]
#[derive(Default)]
struct ExtendedLimits {
    basic: BasicLimits,
    io_counters: [u64; 6],
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory: usize,
    peak_job_memory: usize,
}

#[repr(C)]
#[derive(Default)]
struct Accounting {
    total_user_time: i64,
    total_kernel_time: i64,
    period_user_time: i64,
    period_kernel_time: i64,
    page_faults: u32,
    total_processes: u32,
    active_processes: u32,
    terminated_processes: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> Handle;
    fn SetInformationJobObject(job: Handle, class: i32, info: *const c_void, length: u32) -> i32;
    fn QueryInformationJobObject(job: Handle, class: i32, info: *mut c_void, length: u32, returned: *mut u32) -> i32;
    fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
    fn TerminateJobObject(job: Handle, exit_code: u32) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn ResumeThread(thread: Handle) -> u32;
    fn GetCurrentProcess() -> Handle;
    fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
    fn GetExitCodeProcess(process: Handle, exit_code: *mut u32) -> i32;
}

/// A Windows job object that ends everything in it when it is closed (dropped).
pub struct Job(Handle);

// SAFETY: a job's handle is a kernel object's: any thread may use or close it.
unsafe impl Send for Job {}

impl Job {
    pub fn new() -> io::Result<Job> {
        // SAFETY: no attributes and no name are allowed; the handle is owned by the Job, which closes it.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = Job(handle);
        let mut info = ExtendedLimits::default();
        info.basic.flags = KILL_ON_JOB_CLOSE;
        // SAFETY: info is the structure this class asks for, alive for the call.
        let ok = unsafe {
            SetInformationJobObject(
                job.0,
                EXTENDED_LIMIT_INFORMATION,
                (&raw const info).cast(),
                size_of::<ExtendedLimits>() as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    /// A started program put in the job (with everything it starts from then on).
    pub fn add(&self, child: &Child) -> io::Result<()> {
        // SAFETY: both handles are valid while the job and the child live.
        if unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// How many processes in the job still run.
    pub fn active(&self) -> u32 {
        let mut info = Accounting::default();
        // SAFETY: info is the structure this class fills, alive for the call.
        let ok = unsafe {
            QueryInformationJobObject(
                self.0,
                BASIC_ACCOUNTING_INFORMATION,
                (&raw mut info).cast(),
                size_of::<Accounting>() as u32,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { 0 } else { info.active_processes }
    }

    /// Every process in the job ended now.
    pub fn end(&self) {
        // SAFETY: a valid job handle.
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle is the Job's own, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// The runner in a job of its own, kept open until it ends: every program it starts is in the job too, so when the
/// runner ends, however it ends, Windows ends them.
pub fn contain_this_process() -> io::Result<()> {
    let job = Job::new()?;
    // SAFETY: GetCurrentProcess gives a handle that needs no closing; the job's handle is valid.
    if unsafe { AssignProcessToJobObject(job.0, GetCurrentProcess()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // (kept open for as long as the runner lives: closing it would end the runner itself)
    std::mem::forget(job);
    Ok(())
}

/// A program started in a job of its own.
pub struct Started {
    pub child: Child,
    /// None when Windows refused a job (the program runs all the same: anything it leaves can outlive its part).
    pub job: Option<Job>,
    pub job_error: Option<String>,
}

/// `command` started, its input empty, no window, in a job of its own before it runs: made suspended, put in the
/// job, then let go. (Its output goes where the command says.)
pub fn start(command: &mut Command) -> io::Result<Started> {
    start_with_input(command.stdin(Stdio::null()))
}

/// `start`, its input where the command says.
pub fn start_with_input(command: &mut Command) -> io::Result<Started> {
    command.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW);
    let mut child = command.spawn()?;
    let (job, job_error) = match Job::new().and_then(|job| job.add(&child).map(|()| job)) {
        Ok(job) => (Some(job), None),
        Err(e) => (None, Some(e.to_string())),
    };
    // SAFETY: the main thread's handle is valid while `child` lives.
    if unsafe { ResumeThread(child.main_thread_handle().as_raw_handle()) } == u32::MAX {
        let e = io::Error::last_os_error();
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    Ok(Started { child, job, job_error })
}

/// Whether the process with this id still runs.
pub fn alive(pid: u32) -> bool {
    // SAFETY: a query-only handle, closed below; a process that is gone gives none.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return false;
    }
    let mut code = 0u32;
    // SAFETY: a valid process handle and a place for its exit code.
    let ok = unsafe { GetExitCodeProcess(handle, &raw mut code) };
    // SAFETY: the handle opened above.
    unsafe { CloseHandle(handle) };
    ok != 0 && code == STILL_ACTIVE
}
