//! CPU usage, read from the Windows PDH counters.
//!
//! Samples `\Processor Information(_Total)\% Processor Utility`, the counter
//! Task Manager's CPU column shows. `% Processor Time` reports a different
//! (usually lower) figure because it ignores frequency scaling.

use std::ffi::c_void;
use std::fmt;

type Handle = *mut c_void;

const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const ERROR_SUCCESS: u32 = 0;

/// `PDH_FMT_COUNTERVALUE`: a status word followed by a value union. The union
/// is 8 bytes and 8-byte aligned, so the value lands at offset 8.
#[repr(C)]
#[derive(Default)]
struct FmtCounterValue {
    status: u32,
    value: f64,
}

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(data_source: *const u16, user_data: usize, query: *mut Handle) -> u32;
    fn PdhAddEnglishCounterW(
        query: Handle,
        path: *const u16,
        user_data: usize,
        counter: *mut Handle,
    ) -> u32;
    fn PdhCollectQueryData(query: Handle) -> u32;
    fn PdhGetFormattedCounterValue(
        counter: Handle,
        format: u32,
        kind: *mut u32,
        value: *mut FmtCounterValue,
    ) -> u32;
    fn PdhCloseQuery(query: Handle) -> u32;
}

/// Counter path, in English so it resolves on localized Windows too.
const COUNTER_PATH: &str = r"\Processor Information(_Total)\% Processor Utility";

/// A CPU-usage counter ready to sample.
pub struct CpuUsage {
    query: Handle,
    counter: Handle,
}

// PDH handles are not thread-affine; sampling from another thread is allowed.
unsafe impl Send for CpuUsage {}
unsafe impl Sync for CpuUsage {}

impl CpuUsage {
    /// Add the counter and prime the first sample.
    pub fn new() -> Result<Self, CpuUsageError> {
        let mut query: Handle = std::ptr::null_mut();
        check("PdhOpenQueryW", unsafe {
            PdhOpenQueryW(std::ptr::null(), 0, &mut query)
        })?;

        let path = wide(COUNTER_PATH);
        let mut counter: Handle = std::ptr::null_mut();
        let status = unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) };
        if status != ERROR_SUCCESS {
            unsafe { PdhCloseQuery(query) };
            return Err(CpuUsageError {
                op: "PdhAddEnglishCounterW",
                code: status,
            });
        }

        // The first collect primes the counters; its value is meaningless.
        if let Err(error) = check("PdhCollectQueryData", unsafe { PdhCollectQueryData(query) }) {
            unsafe { PdhCloseQuery(query) };
            return Err(error);
        }

        Ok(Self { query, counter })
    }

    /// CPU usage since the previous call, in percent. Windows' "processor
    /// utility" definition can report slightly over 100 under sustained boost.
    pub fn sample(&self) -> Result<f32, CpuUsageError> {
        check("PdhCollectQueryData", unsafe {
            PdhCollectQueryData(self.query)
        })?;
        let mut value = FmtCounterValue::default();
        check("PdhGetFormattedCounterValue", unsafe {
            PdhGetFormattedCounterValue(
                self.counter,
                PDH_FMT_DOUBLE,
                std::ptr::null_mut(),
                &mut value,
            )
        })?;
        Ok(value.value as f32)
    }
}

impl Drop for CpuUsage {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// A PDH call failed with the given status code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuUsageError {
    /// The PDH function that failed.
    pub op: &'static str,
    /// The `PDH_STATUS` it returned.
    pub code: u32,
}

impl fmt::Display for CpuUsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} failed with status 0x{:08X}", self.op, self.code)
    }
}

impl std::error::Error for CpuUsageError {}

fn check(op: &'static str, status: u32) -> Result<(), CpuUsageError> {
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(CpuUsageError { op, code: status })
    }
}

/// NUL-terminated UTF-16 for the `...W` APIs.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
