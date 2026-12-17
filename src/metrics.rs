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
