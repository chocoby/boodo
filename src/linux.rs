use crate::metrics::Sample;

pub fn sample() -> Option<Sample> {
    sample_with(|path| std::fs::read_to_string(path).ok())
}

fn sample_with(read: impl Fn(&str) -> Option<String>) -> Option<Sample> {
    let ipv4 = read("/proc/net/route").unwrap_or_default();
    let ipv6;
    let name = match route(&ipv4, false) {
        Some(name) => name,
        None => {
            ipv6 = read("/proc/net/ipv6_route")?;
            route(&ipv6, true)?
        }
    };
    counters(&read("/proc/net/dev")?, name)
}

fn route(table: &str, ipv6: bool) -> Option<&str> {
    table
        .lines()
        .filter_map(|line| {
            let f: Vec<_> = line.split_whitespace().collect();
            let (name, flags, metric) = if ipv6 {
                if f.len() < 10
                    || f[0] != "00000000000000000000000000000000"
                    || f[1] != "00"
                    || f[3] != "00"
                {
                    return None;
                }
                (f[9], f[8], u32::from_str_radix(f[5], 16).ok()?)
            } else {
                if f.len() < 8 || f[1] != "00000000" || f[7] != "00000000" {
                    return None;
                }
                (f[0], f[3], f[6].parse().ok()?)
            };
            let flags = u32::from_str_radix(flags, 16).ok()?;
            // Require RTF_UP and exclude RTF_REJECT (including IPv6 null routes).
            (flags & 0x201 == 1).then_some((metric, name))
        })
        .min_by_key(|&(metric, _)| metric)
        .map(|(_, name)| name)
}

fn counters(table: &str, name: &str) -> Option<Sample> {
    table.lines().find_map(|line| {
        let (device, data) = line.rsplit_once(':')?;
        if device.trim() != name {
            return None;
        }
        let mut fields = data.split_whitespace();
        Some(Sample {
            name: name.into(),
            rx: fields.next()?.parse().ok()?,
            tx: fields.nth(7)?.parse().ok()?,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_low_metric_ipv4_then_ipv6() {
        let v4 = "eth0 00000000 00 0003 0 0 100 00000000
wlan0 00000000 00 0003 0 0 10 00000000";
        let v6 = "00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe80 00000001 0 0 00000003 eth1";
        let sample = |ipv4: &str| {
            sample_with(|path| match path {
                "/proc/net/route" => Some(ipv4.into()),
                "/proc/net/ipv6_route" => Some(v6.into()),
                "/proc/net/dev" => Some("wlan0: 1 0 0 0 0 0 0 0 2\neth1: 3 0 0 0 0 0 0 0 4".into()),
                _ => panic!("unexpected path {path}"),
            })
        };
        assert_eq!(sample(v4).unwrap().name, "wlan0");
        assert_eq!(
            sample("lo 00000000 00 0201 0 0 0 00000000").unwrap().name,
            "eth1"
        );
    }

    #[test]
    fn reads_only_selected_interface() {
        let table = "eth0: 1 0 0 0 0 0 0 0 2\neth1: 42 1 2 3 4 5 6 7 108 9";
        let s = counters(table, "eth1").unwrap();
        assert_eq!((s.rx, s.tx), (42, 108));
        assert!(counters(table, "eth2").is_none());
    }
}
