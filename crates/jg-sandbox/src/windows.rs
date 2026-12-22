//! A job object with "kill on job close": closing the handle ends every process of the run.
//! There is no sandbox on Windows (design, accepted risk).

use std::io;

use tokio::process::Child;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};

pub struct Job(HANDLE);

// The handle is only closed, once, in `drop`.
#[allow(unsafe_code)]
// SAFETY: a job handle may be used from any thread.
unsafe impl Send for Job {}
#[allow(unsafe_code)]
// SAFETY: as above; `Job` has no methods that use the handle through `&self`.
unsafe impl Sync for Job {}

impl Job {
    pub fn new() -> io::Result<Self> {
        #[allow(unsafe_code)]
        // SAFETY: null attributes and a null name make an unnamed job with default security.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = Self(handle);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        #[allow(unsafe_code)]
        // SAFETY: `limits` is a valid `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of the given size.
        let set = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&limits).cast(),
                u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(0),
            )
        };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    /// Puts `child` in the job. A process that `child` starts before this call is not in the job.
    pub fn with(self, child: &Child) -> io::Result<Self> {
        let Some(process) = child.raw_handle() else {
            return Ok(self);
        };
        #[allow(unsafe_code)]
        // SAFETY: both handles are open: the job is owned here and the child is still running
        // or not yet waited for.
        let assigned = unsafe { AssignProcessToJobObject(self.0, process) };
        if assigned == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(self)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        // SAFETY: the handle is open and is closed only here.
        unsafe {
            CloseHandle(self.0);
        }
    }
}
