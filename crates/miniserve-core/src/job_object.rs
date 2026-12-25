use std::ffi::c_void;

type Handle = *mut c_void;
type Bool = i32;

const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;

/// JOBOBJECT_BASIC_LIMIT_INFORMATION on x64
#[repr(C)]
struct BasicLimitInfo {
    per_process_user_time_limit: i64,
    per_job_user_time_limit: i64,
    limit_flags: u32,
    _pad1: u32,
    minimum_working_set_size: usize,
    maximum_working_set_size: usize,
    active_process_limit: u32,
    _pad2: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

/// JOBOBJECT_EXTENDED_LIMIT_INFORMATION on x64 (144 bytes)
#[repr(C)]
struct ExtendedLimitInfo {
    basic: BasicLimitInfo,
    io_counters: [u8; 48],
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory_used: usize,
    peak_job_memory_used: usize,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateJobObjectW(lp_job_attributes: *const c_void, lp_name: *const u16) -> Handle;
    fn SetInformationJobObject(
        h_job: Handle,
        job_object_info_class: i32,
        lp_job_object_info: *const c_void,
        cb_job_object_info_length: u32,
    ) -> Bool;
    fn AssignProcessToJobObject(h_job: Handle, h_process: Handle) -> Bool;
    fn CloseHandle(h_object: Handle) -> Bool;
}

/// 创建一个 Job Object，设置 KILL_ON_JOB_CLOSE 标志。
/// 当最后一个句柄关闭时，所有子进程会被自动杀死。
pub fn create_kill_on_close_job() -> Result<Handle, String> {
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return Err(format!(
                "CreateJobObjectW failed: {}",
                std::io::Error::last_os_error()
            ));
        }

        let mut info: ExtendedLimitInfo = std::mem::zeroed();
        info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

        // JobObjectExtendedLimitInformation = 9
        let ret = SetInformationJobObject(
            job,
            9,
            &info as *const _ as *const c_void,
            std::mem::size_of::<ExtendedLimitInfo>() as u32,
        );
        if ret == 0 {
            let err = std::io::Error::last_os_error();
            log::error!(
                "[JobObject] SetInformationJobObject failed: {} (size={})",
                err,
                std::mem::size_of::<ExtendedLimitInfo>()
            );
            let _ = CloseHandle(job);
            return Err(format!("SetInformationJobObject failed: {}", err));
        }

        log::info!(
            "[JobObject] Created OK (size={})",
            std::mem::size_of::<ExtendedLimitInfo>()
        );
        Ok(job)
    }
}

/// 将子进程分配到 Job Object
///
/// # Safety
/// `job` 必须是有效的 Job Object 句柄，`process_handle` 必须是有效的进程句柄。
pub unsafe fn assign_process_to_job(job: Handle, process_handle: Handle) -> Result<(), String> {
    let ret = AssignProcessToJobObject(job, process_handle);
    if ret == 0 {
        return Err(format!(
            "AssignProcessToJobObject failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// 关闭 Job Object 句柄（会触发 KILL_ON_JOB_CLOSE）
///
/// # Safety
/// `job` 必须是有效的 Job Object 句柄，且调用后不得再次使用。
pub unsafe fn close_job(job: Handle) {
    let _ = CloseHandle(job);
}
