//! The battery HAL of the session: `IHealth` 3 of Android 15 r1 over the power
//! sources of the host. It follows `hardware/interfaces/health/aidl/default`
//! and `system/core/healthd`, which read them from the Linux sysfs.
//!
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

use crate::core::constants::android::binder::{INTERFACE, PING};
use crate::core::constants::android::parcel::{
    EX_BAD_PARCELABLE, EX_ILLEGAL_ARGUMENT, EX_SECURITY, EX_SERVICE_SPECIFIC,
    EX_UNSUPPORTED_OPERATION,
};

mod info;
#[cfg(any(feature = "keystore", test))]
mod inspection;
#[cfg(test)]
mod reconstrucao_health;
#[cfg(test)]
mod reconstrucao_trim;

#[cfg(any(feature = "keystore", test))]
pub(crate) use inspection::{Observation, serve_observed};
#[cfg(test)]
pub(crate) use reconstrucao_health::exercise_notifications;

use super::binder::{
    Domain, FixturePrincipal, Parcel,
    host_service::{Call, HostClient, HostEvent, HostService, Service, Stability},
    wire::{Reader, Writer},
};
use crate::platforms::{
    fd_events::Notification,
    power_source::{PowerSource, watch_power},
};
use info::write_info;
use std::os::fd::AsFd;
use std::io::{self, Write};
use std::os::unix::net::UnixStream;

const DESCRIPTOR: &str = "android.hardware.health.IHealth";
const NAME: &str = "android.hardware.health.IHealth/default";
const CALLBACK_DESCRIPTOR: &str = "android.hardware.health.IHealthInfoCallback";
const REGISTER_CALLBACK: u32 = 1;
const UNREGISTER_CALLBACK: u32 = 2;
const HEALTH_INFO_CHANGED: u32 = 1;
const VERSION: i32 = 3;
const HASH: &str = "3bab6273a5491102b29c9d7a1f0efa749533f46d";

use crate::core::constants::android::binder::INTERFACE_VERSION;
use crate::core::constants::android::binder::INTERFACE_HASH;

const STATUS_UNKNOWN: i32 = 2;

/// What the service needs from the processes that call it.
trait Peers {
    fn watch(&self, handle: u32) -> io::Result<()>;
    fn forget(&self, handle: u32, died: bool) -> io::Result<()>;
    fn acknowledge_late(&self, _cookie: u64) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn changed(&self, handle: u32, parcel: Vec<u8>) -> io::Result<()>;
}

// A handle names one binder for as long as it is held, so it is also its cookie.
impl Peers for HostService {
    fn watch(&self, handle: u32) -> io::Result<()> {
        HostService::watch(self, handle, handle.into())
    }

    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        HostService::forget(self, handle, handle.into(), died)
    }

    fn acknowledge_late(&self, cookie: u64) -> io::Result<()> {
        self.domain().death_notification(false, None, cookie)
    }

    fn changed(&self, handle: u32, parcel: Vec<u8>) -> io::Result<()> {
        self.notify(handle, HEALTH_INFO_CHANGED, parcel)
    }
}

struct Health<'a, P> {
    peers: &'a P,
    read: fn() -> io::Result<PowerSource>,
    changes: Option<Notification>,
    // What the callbacks last heard.
    known: Option<PowerSource>,
    callbacks: Vec<u32>,
}

/// Register with the original Service Manager and answer until the session ends.
#[doc(hidden)]
pub fn serve(channel: UnixStream) -> io::Result<()> {
    let service = register(channel)?;
    service.run(&mut Health::new(&service))
}

fn register(channel: UnixStream) -> io::Result<HostService> {
    let domain = Domain::remote(channel, FixturePrincipal::Health)?;
    let service = HostService::register(domain, NAME, Stability::Vintf)?;
    // The supervisor can close its diagnostic streams before the Binder
    // channel. Reporting a transition must never abort service or cleanup.
    let _ = writeln!(io::stdout(), "health: registered");
    Ok(service)
}

/// The raw answer to one call without arguments, or None when the Service
/// Manager hides the service from this participant.
#[doc(hidden)]
pub fn observe(
    channel: UnixStream,
    principal: FixturePrincipal,
    codes: &[u32],
) -> io::Result<Vec<Option<Vec<u8>>>> {
    let client = HostClient::new(Domain::remote(channel, principal)?);
    codes
        .iter()
        .map(|code| client.call_by_name(NAME, DESCRIPTOR, *code))
        .collect()
}

impl<P: Peers> Service for Health<'_, P> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(DESCRIPTOR);
            }
            _ => {
                if let Err(exception) = self.dispatch(call, &mut reply) {
                    // Replace the entire tentative result, including status.
                    // Never expose a partial value after a failed host read.
                    reply.bytes.clear();
                    reply.i32(exception).string("").i32(0); // empty remote stack trace
                    if exception == EX_SERVICE_SPECIFIC {
                        reply.i32(STATUS_UNKNOWN);
                    }
                }
            }
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn died(&mut self, cookie: u64) {
        let Ok(handle @ 1..) = u32::try_from(cookie) else {
            return;
        };
        if let Some(index) = self.callbacks.iter().position(|held| *held == handle) {
            self.release(index, true);
            return;
        }
        // A death queued before unregister still needs its ACK. The broker
        // reserves that cookie until DeathCleared. Never release it twice.
        if let Err(error) = self.peers.acknowledge_late(cookie) {
            let _ = writeln!(io::stderr(), "health: late death ACK: {:?}", error.kind());
        }
    }

    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>> {
        let Some(changes) = &self.changes else {
            return Ok(None);
        };
        loop {
            match changes.consume() {
                Ok(()) => {
                    self.refresh();
                    break;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(self
            .changes
            .as_ref()
            .map(|source| HostEvent::Readable(source.as_fd())))
    }
}

impl<'a, P: Peers> Health<'a, P> {
    fn new(peers: &'a P) -> Self {
        Self {
            peers,
            read: PowerSource::read,
            changes: None,
            known: None,
            callbacks: Vec::new(),
        }
    }

    /// Consult the live owner, never an observation that might already
    /// be stale. The final release and an idle trim are both idempotent.
    fn trim(&mut self) -> bool {
        if !self.callbacks.is_empty() {
            return false;
        }
        self.changes = None;
        self.known = None;
        // swap_remove leaves peak capacity behind. A dormant service has no
        // retention budget, so only the next real registration allocates again.
        self.callbacks = Vec::new();
        true
    }

    /// Tell the callbacks what changed since the last time they heard.
    fn refresh(&mut self) {
        if !self.callbacks.is_empty()
            && let Ok(source) = self.source()
            && self.known.as_ref() != Some(&source)
        {
            self.publish(source);
        }
    }

    /// Status and payload share a single Binder reply. Parcelable lengths
    /// are relative to their own headers, independent of this prefix.
    fn dispatch(&mut self, call: &Call<'_>, output: &mut Writer) -> Result<(), i32> {
        let mut input = Reader::with_objects(call.parcel, call.objects);
        input.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
        let battery = |source: PowerSource| source.battery.unwrap_or_default();
        let supported = |value: Option<i32>| value.ok_or(EX_UNSUPPORTED_OPERATION);
        output.i32(0);
        match call.code {
            REGISTER_CALLBACK => {
                let handle = input.handle().map_err(|_| EX_BAD_PARCELABLE)?;
                // Arm before reading so a concurrent change remains observable.
                // Until the first callback is held the registration is local:
                // either failure below cancels it without affecting other peers.
                let pending = if self.callbacks.is_empty() {
                    Some(watch_power().map_err(|_| EX_SERVICE_SPECIFIC)?)
                } else {
                    None
                };
                let source = self.source()?;
                if !self.callbacks.contains(&handle) {
                    self.peers.watch(handle).map_err(|_| EX_SERVICE_SPECIFIC)?;
                    self.callbacks.push(handle);
                    if pending.is_some() {
                        self.changes = pending;
                    }
                    let _ = writeln!(io::stderr(), "health: callback {handle} registered");
                }
                if self.callbacks.len() > 1 && self.known.as_ref() != Some(&source) {
                    self.publish(source);
                } else {
                    self.tell(handle, Self::notification(&source));
                    self.known = Some(source);
                }
            }
            UNREGISTER_CALLBACK => {
                let handle = input.handle().map_err(|_| EX_BAD_PARCELABLE)?;
                let held = self.callbacks.iter().position(|held| *held == handle);
                self.release(held.ok_or(EX_ILLEGAL_ARGUMENT)?, false);
            }
            // update
            3 => {
                let source = self.source()?;
                self.publish(source);
            }
            // getCurrentNowMicroamps
            5 => {
                let milliamps = battery(self.source()?).milliamps;
                output.i32(supported(milliamps)?.saturating_mul(1000));
            }
            // getCapacity
            7 => {
                output.i32(supported(battery(self.source()?).percent)?);
            }
            // getChargeStatus
            9 => {
                output.i32(info::status(&self.source()?));
            }
            // getHealthInfo
            12 => write_info(&self.source()?, output),
            // getChargingPolicy
            14 => {
                output.i32(info::CHARGING_POLICY_DEFAULT);
            }
            // getBatteryHealthData
            15 => info::write_battery_data(output),
            // The host does not report what the rest asks for, or does not let
            // a program change it.
            4 | 6 | 8 | 10 | 11 | 13 => return Err(EX_UNSUPPORTED_OPERATION),
            INTERFACE_VERSION => {
                output.i32(VERSION);
            }
            INTERFACE_HASH => {
                output.string(HASH);
            }
            _ => return Err(EX_UNSUPPORTED_OPERATION),
        }
        Ok(())
    }

    fn source(&self) -> Result<PowerSource, i32> {
        (self.read)().map_err(|error| {
            let _ = writeln!(io::stderr(), "health: {error}");
            EX_SERVICE_SPECIFIC
        })
    }

    fn publish(&mut self, source: PowerSource) {
        // The payload has no per-client fields. Encode it only for a
        // nonempty audience. Peers::changed consumes a buffer, so transfer
        // the original to the final recipient without changing send order.
        if let Some((&last, others)) = self.callbacks.split_last() {
            let bytes = Self::notification(&source);
            for &handle in others {
                self.tell(handle, bytes.clone());
            }
            self.tell(last, bytes);
            self.known = Some(source);
        } else {
            self.known = None;
        }
    }

    fn notification(source: &PowerSource) -> Vec<u8> {
        let mut parcel = Writer::default();
        parcel.interface(CALLBACK_DESCRIPTOR);
        write_info(source, &mut parcel);
        parcel.bytes
    }

    fn tell(&self, handle: u32, bytes: Vec<u8>) {
        // A callback that is gone is dropped when its death arrives.
        if let Err(error) = self.peers.changed(handle, bytes) {
            let _ = writeln!(io::stderr(), "health: cannot tell {handle}: {error}");
        }
    }

    fn release(&mut self, index: usize, died: bool) {
        let handle = self.callbacks.swap_remove(index);
        self.trim();
        let reason = if died { "died" } else { "unregistered" };
        let _ = writeln!(io::stderr(), "health: callback {handle} {reason}");
        if let Err(error) = self.peers.forget(handle, died) {
            let _ = writeln!(io::stderr(), "health: cannot let go of {handle}: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::power_source::{Battery, Charger};
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct Calls {
        seen: RefCell<Vec<String>>,
        told: Cell<usize>,
        full: Cell<bool>,
    }

    impl Peers for Calls {
        fn watch(&self, handle: u32) -> io::Result<()> {
            if self.full.get() {
                return Err(io::ErrorKind::OutOfMemory.into());
            }
            self.seen.borrow_mut().push(format!("watch {handle}"));
            Ok(())
        }

        fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
            self.seen
                .borrow_mut()
                .push(format!("forget {handle} {died}"));
            Ok(())
        }

        fn changed(&self, handle: u32, parcel: Vec<u8>) -> io::Result<()> {
            let mut input = Reader::new(&parcel);
            input.interface(CALLBACK_DESCRIPTOR).unwrap();
            assert_eq!(input.i32().unwrap(), 1);
            self.seen.borrow_mut().push(format!("tell {handle}"));
            self.told.set(self.told.get() + 1);
            Ok(())
        }
    }

    fn charging() -> io::Result<PowerSource> {
        Ok(PowerSource {
            external: true,
            charger: Some(Charger {
                milliamps: 3000,
                millivolts: 20000,
            }),
            battery: Some(Battery {
                charging: true,
                full: false,
                percent: Some(57),
                millivolts: Some(12_100),
                milliamps: Some(1500),
                cycles: Some(42),
                minutes_to_full: Some(90),
            }),
        })
    }

    fn desktop() -> io::Result<PowerSource> {
        Ok(PowerSource {
            external: true,
            ..PowerSource::default()
        })
    }

    fn service(peers: &Calls, read: fn() -> io::Result<PowerSource>) -> Health<'_, Calls> {
        Health {
            peers,
            read,
            changes: None,
            known: None,
            callbacks: Vec::new(),
        }
    }

    fn call(service: &mut Health<'_, Calls>, code: u32, binder: Option<u32>) -> Vec<i32> {
        let mut parcel = Writer::default();
        parcel.interface(DESCRIPTOR);
        let offset = parcel.bytes.len() as u64;
        if let Some(handle) = binder {
            for word in [0x7368_2a85_u32 as i32, 0, handle as i32, 0, 0, 0, 12] {
                parcel.i32(word);
            }
        }
        raw(service, code, &parcel.bytes, &[offset])
    }

    fn raw(service: &mut Health<'_, Calls>, code: u32, parcel: &[u8], objects: &[u64]) -> Vec<i32> {
        service
            .answer(&Call {
                node: 1,
                pid: 1,
                security_context: &[],
                code,
                uid: 1000,
                parcel,
                objects,
            })
            .bytes
            .chunks(4)
            .map(|word| i32::from_le_bytes(word.try_into().unwrap()))
            .collect()
    }

    const UNSUPPORTED: [i32; 4] = [EX_UNSUPPORTED_OPERATION, 0, 0, 0];

    #[test]
    fn the_battery_of_the_host_becomes_health_info() {
        let peers = Calls::default();
        let mut health = service(&peers, charging);
        assert_eq!(call(&mut health, 5, None), [0, 1_500_000]);
        assert_eq!(call(&mut health, 7, None), [0, 57]);
        assert_eq!(call(&mut health, 9, None), [0, 2]);
        let words = call(&mut health, 12, None);
        assert_eq!(words[..3], [0, 1, 4 * (words.len() as i32 - 2)]);
        assert_eq!(
            words[3..],
            [
                1, 0, 0, 0, 3_000_000, 20_000_000, 2, 1, 1, 57, 12_100, 0, 1_500_000, 42, 0, 0, 0,
                0, 0, 0, 0, -1, 5400, 0, 0, 0, 0, 0
            ]
        );
    }

    #[test]
    fn a_host_without_a_battery_has_only_power() {
        let peers = Calls::default();
        let mut health = service(&peers, desktop);
        for code in [4, 5, 6, 7, 8, 10, 11, 13, 99] {
            assert_eq!(call(&mut health, code, None), UNSUPPORTED, "{code}");
        }
        assert_eq!(call(&mut health, 9, None), [0, 1]);
        let words = call(&mut health, 12, None);
        assert_eq!(words[3], 1); // chargerAcOnline
        assert_eq!(words[9..13], [1, 1, 0, 0]); // status, health, presence, level
    }

    #[test]
    fn a_failing_host_is_an_error_and_not_an_empty_battery() {
        let peers = Calls::default();
        let mut health = service(&peers, || Err(io::ErrorKind::Other.into()));
        let failed = [EX_SERVICE_SPECIFIC, 0, 0, 0, STATUS_UNKNOWN];
        for code in [3, 5, 7, 9, 12] {
            assert_eq!(call(&mut health, code, None), failed, "{code}");
        }
        assert_eq!(peers.told.get(), 0);
    }

    #[test]
    fn observer_is_owned_only_by_live_callbacks() {
        use std::os::fd::AsRawFd;
        let peers = Calls::default();
        let mut health = service(&peers, charging);
        assert_eq!(call(&mut health, 12, None)[0], 0);
        assert!(health.event_source().unwrap().is_none());
        peers.full.set(true);
        assert_eq!(call(&mut health, 1, Some(7))[0], EX_SERVICE_SPECIFIC);
        assert!(health.changes.is_none() && health.callbacks.is_empty());
        peers.full.set(false);
        assert_eq!(call(&mut health, 1, Some(7)), [0]);
        let reader: fn(HostEvent<'_>) -> i32 = |event| match event {
            HostEvent::Readable(fd) => fd.as_raw_fd(),
            _ => {
                panic!("expected a notification")
            }
        };
        let fd = reader(health.event_source().unwrap().unwrap());
        assert_eq!(call(&mut health, 1, Some(8)), [0]);
        assert_eq!(call(&mut health, 2, Some(7)), [0]);
        assert_eq!(reader(health.event_source().unwrap().unwrap()), fd);
        health.died(8);
        assert!(health.changes.is_none() && health.known.is_none());
        health.read = || Err(io::ErrorKind::Other.into());
        assert_eq!(call(&mut health, 1, Some(9))[0], EX_SERVICE_SPECIFIC);
        assert!(health.changes.is_none() && health.callbacks.is_empty());
    }

    #[test]
    fn callbacks_hear_until_they_leave() {
        let peers = Calls::default();
        let mut health = service(&peers, charging);
        assert_eq!(call(&mut health, 1, Some(4)), [0]);
        assert_eq!(call(&mut health, 1, Some(9)), [0]);
        assert_eq!(call(&mut health, 3, None), [0]);
        assert_eq!(call(&mut health, 2, Some(4)), [0]);
        assert_eq!(
            call(&mut health, 2, Some(4)),
            [EX_ILLEGAL_ARGUMENT, 0, 0, 0]
        );
        health.died(7);
        health.died(9);
        health.died(9);
        assert_eq!(call(&mut health, 3, None), [0]);
        assert_eq!(
            *peers.seen.borrow(),
            [
                "watch 4",
                "tell 4",
                "watch 9",
                "tell 9",
                "tell 4",
                "tell 9",
                "forget 4 false",
                "forget 9 true"
            ]
        );
    }

    #[test]
    fn a_callback_is_held_once_and_only_if_it_can_be_watched() {
        let peers = Calls::default();
        let mut health = service(&peers, charging);
        call(&mut health, 1, Some(4));
        call(&mut health, 1, Some(4));
        assert_eq!(health.callbacks, [4]);
        peers.full.set(true);
        assert_eq!(call(&mut health, 1, Some(5))[0], EX_SERVICE_SPECIFIC);
        assert_eq!(health.callbacks, [4]);
        // Without a binder there is nothing to register.
        assert_eq!(call(&mut health, 1, None)[0], EX_BAD_PARCELABLE);
        assert_eq!(call(&mut health, 2, None)[0], EX_BAD_PARCELABLE);
    }

    #[test]
    fn a_change_is_told_once() {
        use std::sync::atomic::{AtomicI32, Ordering};
        static PERCENT: AtomicI32 = AtomicI32::new(10);
        let peers = Calls::default();
        let mut health = service(&peers, || {
            let mut source = charging()?;
            source.battery.as_mut().unwrap().percent = Some(PERCENT.load(Ordering::Relaxed));
            Ok(source)
        });
        call(&mut health, 1, Some(4));
        assert_eq!(peers.told.get(), 1);
        health.refresh();
        assert_eq!(peers.told.get(), 1);
        PERCENT.store(11, Ordering::Relaxed);
        health.refresh();
        health.refresh();
        assert_eq!(peers.told.get(), 2);
    }

    #[test]
    fn only_calls_to_the_interface_are_answered() {
        let peers = Calls::default();
        let mut health = service(&peers, charging);
        let mut other = Writer::default();
        other.interface("android.os.IServiceManager");
        assert_eq!(raw(&mut health, 7, &other.bytes, &[])[0], EX_SECURITY);
        assert_eq!(raw(&mut health, 7, &[], &[])[0], EX_SECURITY);
        assert!(raw(&mut health, PING, &[], &[]).is_empty());
        assert_eq!(call(&mut health, INTERFACE_VERSION, None), [0, VERSION]);
        assert_eq!(call(&mut health, INTERFACE_HASH, None)[..2], [0, 40]);
    }
}
