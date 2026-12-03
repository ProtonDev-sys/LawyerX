//! Child processes that end with LawyerX: they are put in one Job Object that kills everything in
//! it when the last handle to it closes, which Windows does when LawyerX exits for any reason.

use std::sync::OnceLock;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE};

struct Job(HANDLE);
// The handle is only used to assign processes, which Windows allows from any thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

fn job() -> Option<&'static Job> {
    static JOB: OnceLock<Option<Job>> = OnceLock::new();
    JOB.get_or_init(|| unsafe {
        let h = CreateJobObjectW(None, None).ok()?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(h, JobObjectExtendedLimitInformation, &info as *const _ as *const _, std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32).ok()?;
        Some(Job(h))
    })
    .as_ref()
}

/// Ties a child process (its raw handle) to LawyerX's lifetime. Returns false if Windows refused.
pub fn end_with_app(process: isize) -> bool {
    let Some(j) = job() else { return false };
    unsafe { AssignProcessToJobObject(j.0, HANDLE(process as *mut _)).is_ok() }
}
