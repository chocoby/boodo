use std::time::Instant;

pub fn hostname() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: gethostname writes at most buf.len() bytes to this buffer.
    if unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } != 0 {
        return "--".into();
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).replace(char::is_control, "?")
}

pub fn load() -> Option<f64> {
    let mut value = 0.;
    // SAFETY: getloadavg may write one double to this slot.
    (unsafe { libc::getloadavg(&mut value, 1) } == 1).then_some(value)
}

/// Returns available memory in bytes, or None when it cannot be determined.
pub fn memory() -> Option<u64> {
    #[cfg(target_os = "macos")]
    return macos_memory();
    #[cfg(target_os = "linux")]
    return linux_memory();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    return None;
}

#[cfg(target_os = "macos")]
fn macos_memory() -> Option<u64> {
    // Available pages approximate Activity Monitor's "Free" + "Inactive"
    // (reclaimable cache): everything that is neither used nor active.
    let mut stats: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: host_statistics64 writes vm_statistics64_data_t to stats and
    // sets count to the number of integer_t values written. Release the
    // send right acquired by mach_host_self even if the query fails.
    let result = unsafe {
        let host = mach2::mach_init::mach_host_self();
        let result = libc::host_statistics64(
            host,
            libc::HOST_VM_INFO64,
            (&mut stats as *mut libc::vm_statistics64_data_t).cast(),
            &mut count,
        );
        mach2::mach_port::mach_port_deallocate(mach2::traps::mach_task_self(), host);
        result
    };
    if result != 0 {
        return None;
    }
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if page <= 0 {
        return None;
    }
    let page = page as u64;
    let free = u64::from(stats.free_count).saturating_mul(page);
    let inactive = u64::from(stats.inactive_count).saturating_mul(page);
    Some(free.saturating_add(inactive))
}

#[cfg(target_os = "linux")]
fn linux_memory() -> Option<u64> {
    parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

#[cfg(any(target_os = "linux", test))]
fn parse_meminfo(table: &str) -> Option<u64> {
    let line = table
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))?;
    let mut fields = line.split_whitespace();
    let kb = fields.next()?.parse::<u64>().ok()?;
    if fields.next()? != "kB" {
        return None;
    }
    kb.checked_mul(1024)
}

/// Bounded history of load samples, one entry per sampling interval.
/// Values are scaled by 100 (0.01 resolution, matching the displayed
/// format); a failed sample keeps its slot as `None`.
#[derive(Default)]
pub struct History {
    samples: Vec<Option<u64>>,
}

impl History {
    pub const CAPACITY: usize = 60;

    pub fn push(&mut self, load: Option<f64>) {
        if self.samples.len() == Self::CAPACITY {
            self.samples.remove(0);
        }
        self.samples.push(load.map(|v| (v * 100.0).round() as u64));
    }

    pub fn as_slice(&self) -> &[Option<u64>] {
        &self.samples
    }
}

pub struct Sample {
    pub name: String,
    pub rx: u64,
    pub tx: u64,
}

#[derive(Default)]
pub struct Meter {
    previous: Option<(Sample, Instant)>,
}

impl Meter {
    pub fn update(&mut self, sample: Option<Sample>, now: Instant) -> Option<[f64; 2]> {
        let (old, then) = std::mem::replace(&mut self.previous, sample.map(|s| (s, now)))?;
        let (new, _) = self.previous.as_ref()?;
        let seconds = now.duration_since(then).as_secs_f64();
        if new.name != old.name || seconds == 0. {
            return None;
        }
        Some([
            new.rx.checked_sub(old.rx)? as f64 / seconds,
            new.tx.checked_sub(old.tx)? as f64 / seconds,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn reads_available_memory_in_bytes() {
        let table = "MemTotal: 16384 kB\nMemFree: 1024 kB\nMemAvailable:  4096 kB\n";
        assert_eq!(parse_meminfo(table), Some(4096 * 1024));
        assert_eq!(parse_meminfo("MemFree: 1024 kB"), None);
        assert_eq!(parse_meminfo("MemAvailable: invalid kB"), None);
        assert_eq!(parse_meminfo("MemAvailable: 42 MB"), None);
        assert_eq!(parse_meminfo("MemAvailable: 18446744073709551615 kB"), None);
    }

    #[test]
    fn history_scales_and_keeps_none_slots() {
        let mut h = History::default();
        h.push(Some(1.23));
        h.push(None);
        h.push(Some(0.0));
        assert_eq!(h.as_slice(), [Some(123), None, Some(0)]);
    }

    #[test]
    fn history_evicts_oldest_beyond_capacity() {
        let mut h = History::default();
        for i in 0..=History::CAPACITY {
            h.push(Some(i as f64));
        }
        assert_eq!(h.as_slice().len(), History::CAPACITY);
        assert_eq!(h.as_slice().first(), Some(&Some(100)));
        assert_eq!(
            h.as_slice().last(),
            Some(&Some(History::CAPACITY as u64 * 100))
        );
    }

    #[test]
    fn rates_reset_and_recover() {
        let mut m = Meter::default();
        let start = Instant::now();
        let time = |i| start + Duration::from_millis(i);
        let read = |name: &str, rx, tx| {
            Some(Sample {
                name: name.into(),
                rx,
                tx,
            })
        };
        assert_eq!(m.update(read("a", 10, 10), time(0)), None);
        assert_eq!(m.update(read("a", 60, 20), time(500)), Some([100., 20.]));
        assert_eq!(m.update(read("a", 20, 30), time(1000)), None);
        assert_eq!(m.update(read("b", 100, 100), time(2000)), None);
        assert_eq!(m.update(None, time(3000)), None);
        assert_eq!(m.update(read("b", 200, 200), time(4000)), None);
        assert_eq!(m.update(read("b", 200, 200), time(5000)), Some([0., 0.]));
    }
}
