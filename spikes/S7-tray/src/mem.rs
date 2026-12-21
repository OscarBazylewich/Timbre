//! A process's memory as Task Manager counts it: its private bytes (commit), its working set, and the private part
//! of the working set (Task Manager's "Memory" column), in MB of 1,048,576 bytes; and the working set given back to
//! Windows (1.7.17's winsys.trim_memory: K32EmptyWorkingSet).

use serde_json::{Value, json};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, K32EmptyWorkingSet, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Threading::GetCurrentProcess;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    pub private: f64,
    pub working_set: f64,
    pub private_working_set: f64,
    pub peak_working_set: f64,
}

const MB: f64 = 1_048_576.0;

impl Memory {
    pub fn json(&self) -> Value {
        let r = |v: f64| (v * 10.0).round() / 10.0;
        json!({
            "private_mb": r(self.private),
            "working_set_mb": r(self.working_set),
            "private_working_set_mb": r(self.private_working_set),
            "peak_working_set_mb": r(self.peak_working_set),
        })
    }
}

/// A process's numbers (it needs PROCESS_QUERY_LIMITED_INFORMATION); None when Windows won't say.
pub fn of(process: HANDLE) -> Option<Memory> {
    let mut m =
        PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    unsafe {
        GetProcessMemoryInfo(
            process,
            (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX2).cast::<PROCESS_MEMORY_COUNTERS>(),
            m.cb,
        )
    }
    .ok()?;
    Some(Memory {
        private: m.PrivateUsage as f64 / MB,
        working_set: m.WorkingSetSize as f64 / MB,
        private_working_set: m.PrivateWorkingSetSize as f64 / MB,
        peak_working_set: m.PeakWorkingSetSize as f64 / MB,
    })
}

pub fn own() -> Option<Memory> {
    of(unsafe { GetCurrentProcess() })
}

/// This process's working set given back to Windows; whether Windows did it.
pub fn trim() -> bool {
    unsafe { K32EmptyWorkingSet(GetCurrentProcess()) }.as_bool()
}
