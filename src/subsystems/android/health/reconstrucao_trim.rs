//! Measure only storage owned by Health. Binder peers and power readings are
//! local fixtures, while dispatch and host notification registration are real.
use super::inspection::Observed;
use super::*;
use super::reconstrucao_health::{Clients, call};

fn service(peers: &Clients) -> Health<'_, Clients> {
    let mut health = Health::new(peers);
    health.read = || Ok(PowerSource::default());
    health
}

fn callback(service: &mut impl Service, code: u32, handle: u32) {
    assert_eq!(call(service, code, Some(handle)), 0);
}

fn check_idle(health: &Health<'_, Clients>) {
    assert!(health.callbacks.is_empty());
    assert!(health.changes.is_none());
    assert!(health.known.is_none());
    assert_eq!(health.callbacks.capacity(), 0);
}

#[test]
fn last_unregister_reclaims_capacity() {
    let peers = Clients::default();
    let mut health = service(&peers);
    for id in 1..=17 {
        callback(&mut health, REGISTER_CALLBACK, id);
    }
    let capacity = health.callbacks.capacity();
    assert!(capacity >= 17);
    for id in 1..17 {
        callback(&mut health, UNREGISTER_CALLBACK, id);
        assert_eq!(health.callbacks.capacity(), capacity);
    }
    assert_eq!(health.callbacks, [17]);
    assert!(!health.trim());
    callback(&mut health, UNREGISTER_CALLBACK, 17);
    assert_eq!(peers.released.borrow().len(), 17);
    check_idle(&health);
}

#[test]
fn last_death_reclaims_capacity() {
    let peers = Clients::default();
    let mut health = service(&peers);
    callback(&mut health, REGISTER_CALLBACK, 7);
    callback(&mut health, REGISTER_CALLBACK, 8);
    health.died(8);
    health.died(8);
    assert!(!health.trim());
    assert_eq!(health.callbacks, [7]);
    health.died(7);
    health.died(7);
    assert_eq!(*peers.released.borrow(), [(8, true), (7, true)]);
    check_idle(&health);
}

#[test]
fn trim_preserves_reactivated_consumers() {
    let peers = Clients::default();
    let mut events = Vec::new();
    let mut owner = Observed::new(service(&peers), |event| {
        events.push((event.generation, event.consumers, event.resources));
    });
    callback(&mut owner, REGISTER_CALLBACK, 7);
    owner.died(7);
    // Exercise the idle decision independently of automatic release.
    owner.health.callbacks.reserve(32);
    assert!(owner.health.trim());
    check_idle(&owner.health);
    assert!(owner.health.trim());
    callback(&mut owner, REGISTER_CALLBACK, 8);
    let capacity = owner.health.callbacks.capacity();
    owner.health.read = || panic!("trim sampled power");
    assert!(!owner.health.trim());
    assert_eq!(owner.health.callbacks, [8]);
    assert_eq!(owner.health.callbacks.capacity(), capacity);
    assert!(owner.health.known.is_some());
    assert!(owner.health.changes.is_some());
    assert_eq!(*peers.released.borrow(), [(7, true)]);
    owner.died(8);
    check_idle(&owner.health);
    assert_eq!(
        events,
        [(0, 0, 0), (1, 1, 1), (1, 0, 0), (2, 1, 1), (2, 0, 0)]
    );
}
