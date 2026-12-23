use std::{fmt, str::FromStr};

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MacAddr(pub [u8; 6]);

impl MacAddr {
    /// `None` for anything that cannot identify a single device: wrong length,
    /// all zeros, broadcast or multicast.
    pub fn from_slice(b: &[u8]) -> Option<Self> {
        let a: [u8; 6] = b.try_into().ok()?;
        (a != [0; 6] && a[0] & 1 == 0).then_some(Self(a))
    }

    /// Locally administered: phones use such addresses for Wi-Fi privacy, so
    /// there is no vendor behind them and they may change.
    pub fn is_randomized(&self) -> bool {
        self.0[0] & 2 != 0
    }
}

impl fmt::Display for MacAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d, e, g] = self.0;
        write!(f, "{a:02X}:{b:02X}:{c:02X}:{d:02X}:{e:02X}:{g:02X}")
    }
}

impl fmt::Debug for MacAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for MacAddr {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        let parts: Vec<u8> = s
            .split([':', '-'])
            .map(|p| if p.len() == 2 { u8::from_str_radix(p, 16) } else { u8::from_str_radix("x", 16) })
            .collect::<Result<_, _>>()
            .map_err(|_| ())?;
        parts.try_into().map(MacAddr).map_err(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        let m: MacAddr = "dc-f8-b9-e6-85-7a".parse().unwrap();
        assert_eq!(m.to_string(), "DC:F8:B9:E6:85:7A");
        assert!("dc-f8-b9".parse::<MacAddr>().is_err());
        assert!("zz:f8:b9:e6:85:7a".parse::<MacAddr>().is_err());
    }

    #[test]
    fn rejects_addresses_that_are_not_one_device() {
        assert!(MacAddr::from_slice(&[0; 6]).is_none());
        assert!(MacAddr::from_slice(&[0xff; 6]).is_none());
        assert!(MacAddr::from_slice(&[0x01, 0, 0x5e, 0, 0, 1]).is_none());
        assert!(MacAddr::from_slice(&[]).is_none());
    }

    #[test]
    fn detects_randomized() {
        assert!("16:ED:8E:32:42:E8".parse::<MacAddr>().unwrap().is_randomized());
        assert!(!"DC:F8:B9:E6:85:7A".parse::<MacAddr>().unwrap().is_randomized());
    }
}
