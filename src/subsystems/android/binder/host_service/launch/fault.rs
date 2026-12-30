//! AET-135: what the client would ask if the world had changed while it waited.
//! The real PackageManager and ActivityManager must then refuse it.
use super::*;
use crate::core::constants::environment as env_keys;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Another certificate by the second signature check.
    Certificate,
    /// The component is gone by the second resolution.
    Removed,
    /// The user is not running.
    User,
    /// The component is gone by the time ActivityManager starts it.
    Start,
}

pub(super) struct Fault {
    kind: Option<Kind>,
    seen: usize,
}

impl Fault {
    pub(super) fn from_env() -> io::Result<Self> {
        let kind = match std::env::var(env_keys::TEST_CLIENT_FAULT).as_deref() {
            Err(std::env::VarError::NotPresent) => None,
            Ok(name) => Some(Self::named(name)?),
            Err(_) => return Err(BAD.into()),
        };
        Ok(Self { kind, seen: 0 })
    }

    fn named(name: &str) -> io::Result<Kind> {
        Ok(match name {
            "certificate" => Kind::Certificate,
            "removed" => Kind::Removed,
            "user" => Kind::User,
            "start" => Kind::Start,
            _ => return Err(BAD.into()),
        })
    }

    pub(super) fn apply(&mut self, code: u32, mut request: Writer) -> io::Result<Writer> {
        let Some(kind) = self.kind else {
            return Ok(request);
        };
        let (target, turn) = match kind {
            Kind::Certificate => (169, 2),
            Kind::Removed => (11, 2),
            Kind::User => (114, 1),
            Kind::Start => (140, 1),
        };
        self.seen += usize::from(code == target);
        if code != target || self.seen != turn {
            return Ok(request);
        }
        let bytes = &mut request.bytes;
        let at = match kind {
            // Before the hash type.
            Kind::Certificate => bytes.len().checked_sub(5).ok_or(BAD)?,
            // Before the flags.
            Kind::User => bytes.len().checked_sub(8).ok_or(BAD)?,
            Kind::Removed | Kind::Start => {
                // The class is the last name with the "Activity" suffix.
                let tail = b"A\0c\0t\0i\0v\0i\0t\0y\0";
                let start = bytes
                    .windows(tail.len())
                    .rposition(|window| window == tail)
                    .ok_or(BAD)?;
                start + tail.len() - 2
            }
        };
        bytes[at] ^= 1;
        let _ = writeln!(io::stderr(), "launch-client: fault at code={code}");
        Ok(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_fault_changes_one_request_once() -> io::Result<()> {
        for (name, target, turn) in [
            ("certificate", 169, 2),
            ("removed", 11, 2),
            ("user", 114, 1),
            ("start", 140, 1),
        ] {
            let mut fault = Fault {
                kind: Some(Fault::named(name)?),
                seen: 0,
            };
            let mut changed = vec![];
            for (i, code) in [169, 11, 114, 11, 169, 140].into_iter().enumerate() {
                let request = start_request("pkg", "pkg.CounterActivity");
                let before = request.bytes.clone();
                let after = fault.apply(code, request)?.bytes;
                assert_eq!(before.len(), after.len());
                if before != after {
                    changed.push((i, code));
                }
            }
            assert_eq!(changed.len(), 1, "{name}");
            assert_eq!(changed[0].1, target);
            assert_eq!(changed[0].0 > 2, turn == 2 || target == 140);
        }
        assert!(Fault::named("other").is_err());
        Ok(())
    }
}
