//! Keep access decisions and channel failure semantics on the same connection.
use super::FixturePrincipal;
use crate::core::constants::android::identity::SYSTEM_UID;
use std::{
    io::{ErrorKind, Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

pub(in super::super) struct Policy {
    channel: UnixStream,
    usable: bool,
}

impl Policy {
    pub(in super::super) fn new(channel: UnixStream) -> std::io::Result<Self> {
        channel.peer_addr()?;
        channel.set_nonblocking(false)?;
        let timeout = Some(Duration::from_secs(2));
        channel.set_read_timeout(timeout)?;
        channel.set_write_timeout(timeout)?;
        Ok(Self {
            channel,
            usable: true,
        })
    }

    pub(in super::super) fn context_manager(
        &mut self,
        principal: FixturePrincipal,
    ) -> std::io::Result<bool> {
        let context = principal.context();
        self.query(format_args!("{context} {context} binder set_context_mgr"))
    }

    pub(in super::super) fn manage_display(
        &mut self,
        principal: FixturePrincipal,
    ) -> std::io::Result<bool> {
        if !matches!(
            principal,
            FixturePrincipal::SystemServer | FixturePrincipal::HostedActivity(_)
        ) || principal.uid() != SYSTEM_UID
        {
            return Ok(false);
        }
        self.query_all(
            principal,
            &[
                "u:object_r:display_service:s0 service_manager add",
                "u:object_r:surfaceflinger_service:s0 service_manager find",
                "u:r:surfaceflinger:s0 binder call",
            ],
        )
    }

    pub(in super::super) fn enable_system_data_verity(
        &mut self,
        principal: FixturePrincipal,
    ) -> std::io::Result<bool> {
        if !matches!(principal, FixturePrincipal::SystemServer) {
            return Ok(false);
        }
        self.query(format_args!("enable-verity {}", principal.context()))
    }

    pub(in super::super) fn suspend_blocker(
        &mut self,
        principal: FixturePrincipal,
    ) -> std::io::Result<bool> {
        if !matches!(principal, FixturePrincipal::SystemServer) || principal.uid() != SYSTEM_UID {
            return Ok(false);
        }
        self.query_all(
            principal,
            &[
                "u:object_r:hal_system_suspend_service:s0 service_manager find",
                "u:r:system_suspend:s0 binder call",
                "u:r:system_suspend:s0 binder transfer",
            ],
        )
    }

    pub(in super::super) fn change_keystore_user(
        &mut self,
        caller: FixturePrincipal,
    ) -> std::io::Result<bool> {
        if !matches!(caller, FixturePrincipal::SystemServer) {
            return Ok(false);
        }
        self.query(format_args!(
            "{} {} keystore2 change_user",
            caller.context(),
            FixturePrincipal::Keystore.context()
        ))
    }

    pub(in super::super) fn locksettings_key(
        &mut self,
        caller: FixturePrincipal,
        operation: &str,
    ) -> std::io::Result<bool> {
        if !matches!(caller, FixturePrincipal::SystemServer) {
            return Ok(false);
        }
        self.query(format_args!(
            "{} u:object_r:locksettings_key:s0 keystore2_key {operation}",
            caller.context()
        ))
    }

    pub(in super::super) fn binder_call(
        &mut self,
        caller: FixturePrincipal,
        target: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.query(format_args!(
            "{} {} binder call",
            caller.context(),
            target.context()
        ))
    }

    pub(in super::super) fn binder_transfer(
        &mut self,
        caller: FixturePrincipal,
        target: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.query(format_args!(
            "{} {} binder transfer",
            caller.context(),
            target.context()
        ))
    }

    pub(in super::super) fn fd_use(
        &mut self,
        recipient: FixturePrincipal,
        opener: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.query(format_args!(
            "{} {} fd use",
            recipient.context(),
            opener.context()
        ))
    }

    pub(in super::super) fn reach_zygote(&mut self) -> std::io::Result<bool> {
        self.query_all(
            FixturePrincipal::SystemServer,
            &[
                "u:object_r:zygote_socket:s0 sock_file write",
                "u:r:zygote:s0 unix_stream_socket connectto",
            ],
        )
    }

    /// Whether the caller may connect to the lmkd socket.
    pub(in super::super) fn reach_lmkd(
        &mut self,
        caller: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.query_all(
            caller,
            &[
                "u:object_r:lmkd_socket:s0 sock_file write",
                "u:r:lmkd:s0 unix_stream_socket connectto",
            ],
        )
    }

    /// Whether lmkd may set the priority of a process and end it.
    pub(in super::super) fn end_process(
        &mut self,
        target: FixturePrincipal,
    ) -> std::io::Result<bool> {
        let lmkd = FixturePrincipal::Lmkd.context();
        let target = target.context();
        Ok(self.query(format_args!("{lmkd} {target} file write"))?
            && self.query(format_args!("{lmkd} {target} process sigkill"))?)
    }

    pub(in super::super) fn set_manager_readiness(
        &mut self,
        caller: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.set_property(caller, "u:object_r:servicemanager_prop:s0")
    }

    pub(in super::super) fn set_property(
        &mut self,
        caller: FixturePrincipal,
        target: &str,
    ) -> std::io::Result<bool> {
        self.query(format_args!(
            "{} {target} property_service set",
            caller.context()
        ))
    }

    pub(in super::super) fn access_vector(
        &mut self,
        query: &str,
    ) -> std::io::Result<Option<[u32; 6]>> {
        self.exchange(format_args!("{query}"), |channel, code| match code {
            2 => Ok(None),
            3 => {
                let mut payload = [0; 24];
                channel.read_exact(&mut payload)?;
                Ok(Some(std::array::from_fn(|i| {
                    let start = i * 4;
                    u32::from_le_bytes(payload[start..start + 4].try_into().expect("vetor SELinux"))
                })))
            }
            _ => Err(ErrorKind::InvalidData.into()),
        })
    }

    fn query(&mut self, query: std::fmt::Arguments<'_>) -> std::io::Result<bool> {
        self.exchange(query, |_, code| match code {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ErrorKind::InvalidData.into()),
        })
    }

    /// Everything that one operation needs, in this order. The first refusal
    /// answers for all: nothing is asked after it.
    fn query_all(&mut self, source: FixturePrincipal, accesses: &[&str]) -> std::io::Result<bool> {
        let source = source.context();
        for access in accesses {
            if !self.query(format_args!("{source} {access}"))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn exchange<T>(
        &mut self,
        query: std::fmt::Arguments<'_>,
        read_response: impl FnOnce(&mut UnixStream, u8) -> std::io::Result<T>,
    ) -> std::io::Result<T> {
        if !self.usable {
            return Err(ErrorKind::NotConnected.into());
        }
        // Endpoints share this channel under the broker's policy lock. Build
        // one length-prefixed request in place. Reject an oversized query
        // before sending any bytes, without poisoning subsequent decisions.
        const MAX_QUERY: usize = 1023;
        let mut frame = [0u8; 2 + MAX_QUERY];
        let mut output = &mut frame[2..];
        output
            .write_fmt(query)
            .map_err(|_| ErrorKind::InvalidInput)?;
        let len = MAX_QUERY - output.len();
        frame[..2].copy_from_slice(&(len as u16).to_le_bytes());
        let mut code = [0];
        let result = self.channel.write_all(&frame[..2 + len]).and_then(|()| {
            self.channel.read_exact(&mut code)?;
            read_response(&mut self.channel, code[0])
        });
        if result.is_err() {
            self.usable = false;
            crate::platforms::unix_stream::retire(&self.channel);
        }
        result
    }
}

/// Check the property access required by the visual profile on the very
/// connection the broker will use. No synthetic reply substitutes for libsepol.
#[cfg(feature = "keystore")]
pub(crate) fn visual_property_policy(
    channel: UnixStream,
    install: bool,
) -> std::io::Result<UnixStream> {
    let mut policy = Policy::new(channel)?;
    let mut expect = |source: &str, label: &str, perm: &str, expected: bool| {
        let request = format_args!("u:r:{source}:s0 u:object_r:{label}:s0 file {perm}");
        if policy.query(request)? != expected {
            return Err(std::io::Error::new(
                ErrorKind::PermissionDenied,
                request.to_string(),
            ));
        }
        Ok(())
    };
    let primary = if install {
        "default_prop"
    } else {
        "init_service_status_private_prop"
    };
    expect("system_server", primary, "write", false)?;
    for permission in ["read", "open", "getattr", "map"] {
        expect("system_server", primary, permission, true)?;
        if !install {
            for label in ["default_prop", "camera_config_prop", "config_prop"] {
                expect("system_server", label, permission, true)?;
            }
            expect("system_app", "config_prop", permission, true)?;
        }
    }
    Ok(policy.channel)
}
