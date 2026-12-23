//! Transições de posse nativa de um nó exportado pela UAPI Binder.

use super::parcel::{Message, Object};
use std::{io, sync::Arc};

pub(crate) const WEAK: u8 = 1;
pub(crate) const STRONG: u8 = 2;

#[derive(Default)]
pub(super) struct NodeRefs {
    strong: usize,
    weak: usize,
    held: u8,
    awaiting_done: u8,
    queued: bool,
}

impl NodeRefs {
    fn needed(&self) -> u8 {
        let strong = self.strong != 0 || self.awaiting_done & STRONG != 0;
        let weak = strong || self.weak != 0 || self.awaiting_done & WEAK != 0;
        (u8::from(weak) * WEAK) | (u8::from(strong) * STRONG)
    }

    pub(super) fn idle(&self) -> bool {
        self.needed() == 0 && self.held == 0 && !self.queued
    }

    fn schedule(&mut self, object: &Arc<Object>, tid: Option<i64>) -> io::Result<()> {
        if self.queued || self.held == self.needed() {
            return Ok(());
        }
        let owner = object.owner.upgrade().ok_or(io::ErrorKind::NotConnected)?;
        owner.post(Message::NodeWork(object.clone(), tid))?;
        self.queued = true;
        Ok(())
    }
}

pub(super) struct NodeHold {
    object: Arc<Object>,
    kind: u8,
}

impl Object {
    pub(super) fn hold(self: &Arc<Self>, kind: u8, tid: Option<i64>) -> io::Result<NodeHold> {
        let mut refs = self.refs.lock().unwrap_or_else(|e| e.into_inner());
        if kind == STRONG && tid.is_none() && refs.strong == 0 && refs.held & STRONG == 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if kind == STRONG {
            refs.strong += 1;
        } else {
            refs.weak += 1;
        }
        if let Err(error) = refs.schedule(self, tid) {
            if kind == STRONG {
                refs.strong -= 1;
            } else {
                refs.weak -= 1;
            }
            return Err(error);
        }
        Ok(NodeHold {
            object: self.clone(),
            kind,
        })
    }

    // binder_ioctl_get_node_info_for_ref counts one strong hold per importing
    // process, local buffer pins and pending BR_* acknowledgements. Imported
    // weak holds do not contribute to local_weak_refs.
    pub(super) fn node_counts(&self) -> io::Result<(u32, u32)> {
        let refs = self.refs.lock().map_err(|_| io::ErrorKind::Other)?;
        let strong = u32::try_from(refs.strong)
            .ok()
            .and_then(|n| n.checked_add(u32::from(refs.awaiting_done & STRONG != 0)))
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok((strong, u32::from(refs.awaiting_done & WEAK != 0)))
    }

    pub(super) fn take_transitions(&self) -> (u8, u8) {
        let mut refs = self.refs.lock().unwrap_or_else(|e| e.into_inner());
        let needed = refs.needed();
        let acquire = needed & !refs.held;
        let release = refs.held & !needed;
        refs.held = needed;
        refs.awaiting_done |= acquire;
        refs.queued = false;
        (acquire, release)
    }

    pub(super) fn acknowledge(self: &Arc<Self>, kind: u8) -> io::Result<()> {
        let mut refs = self.refs.lock().unwrap_or_else(|e| e.into_inner());
        if refs.awaiting_done & kind == 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        refs.awaiting_done &= !kind;
        refs.schedule(self, None)
    }
}

impl Drop for NodeHold {
    fn drop(&mut self) {
        let mut refs = self.object.refs.lock().unwrap_or_else(|e| e.into_inner());
        if self.kind == STRONG {
            refs.strong -= 1;
        } else {
            refs.weak -= 1;
        }
        // A disconnected exporter has no native references left to release.
        let _ = refs.schedule(&self.object, None);
    }
}
