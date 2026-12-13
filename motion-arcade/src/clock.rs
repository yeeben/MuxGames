unsafe extern "C" {
    fn clock_gettime_nsec_np(clock_id: libc::clockid_t) -> u64;
}

/// Seconds on the host clock (`mach_absolute_time`), the clock camera frame
/// timestamps use, so capture times and render times can be subtracted.
pub fn host_now() -> f64 {
    unsafe { clock_gettime_nsec_np(libc::CLOCK_UPTIME_RAW) as f64 * 1e-9 }
}
