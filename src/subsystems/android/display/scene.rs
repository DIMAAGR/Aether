//! Session compositor state. Android references are capabilities to scene objects;
//! the scene owns their hierarchy independently of rendering resources.
use std::collections::BTreeMap;

pub(super) const HIDDEN: u32 = 4;
const OPAQUE: u32 = 0x400;
pub(super) const NO_COLOR_FILL: u32 = 0x4000;
const CONTAINER: u32 = 0x80000;
const EFFECT: u32 = 0x20000;
const TYPE_MASK: u32 = 0xf0000;
const MAX_LAYERS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct LayerId(i32);

impl LayerId {
    pub(super) fn from_binder(node: u64) -> Option<Self> {
        let id = node.checked_sub(1 << 32)?.try_into().ok()?;
        (id > 0).then_some(Self(id))
    }

    pub(super) fn binder(self) -> u64 {
        (1 << 32) + self.0 as u64
    }

    pub(super) fn sequence(self) -> i32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Error {
    Missing,
    Owner,
    Unsupported,
    Invalid,
    Capacity,
}

#[derive(Clone)]
pub(super) struct Placement {
    pub(super) parent: Option<LayerId>,
    pub(super) relative_to: Option<LayerId>,
    pub(super) position: [f32; 2],
    pub(super) matrix: [f32; 4],
    pub(super) crop: [i32; 4],
    pub(super) z: i32,
    pub(super) layer_stack: u32,
    pub(super) alpha: f32,
    pub(super) hidden: bool,
    pub(super) attached_to_display: bool,
}

struct Layer {
    owner: u32,
    name: String,
    metadata: BTreeMap<u32, Vec<u8>>,
    flags: u32,
    handle_alive: bool,
    placement: Placement,
}

pub(super) struct Creation {
    pub(super) name: String,
    pub(super) flags: u32,
    pub(super) parent: Option<LayerId>,
    pub(super) metadata: BTreeMap<u32, Vec<u8>>,
}

#[derive(Default)]
pub(super) struct Update {
    pub(super) parent: Option<Option<LayerId>>,
    pub(super) z: Option<(i32, Option<LayerId>)>,
    pub(super) position: Option<[f32; 2]>,
    pub(super) matrix: Option<[f32; 4]>,
    pub(super) crop: Option<[i32; 4]>,
    pub(super) alpha: Option<f32>,
    pub(super) hidden: Option<bool>,
    pub(super) layer_stack: Option<u32>,
}

#[derive(Default)]
pub(super) struct Scene {
    next: i32,
    layers: BTreeMap<LayerId, Layer>,
}

impl Scene {
    pub(super) fn revoke(&mut self) {
        if !self.layers.is_empty() {
            eprintln!("surfaceflinger: revoked {} scene layers", self.layers.len());
            self.layers.clear();
        }
    }

    fn owned(&self, owner: u32, id: LayerId) -> Result<&Layer, Error> {
        let layer = self
            .layers
            .get(&id)
            .filter(|layer| layer.handle_alive)
            .ok_or(Error::Missing)?;
        if layer.owner != owner {
            return Err(Error::Owner);
        }
        Ok(layer)
    }

    pub(super) fn create(&mut self, owner: u32, create: Creation) -> Result<LayerId, Error> {
        let Creation {
            name,
            flags,
            parent,
            metadata,
        } = create;
        if (flags & TYPE_MASK != CONTAINER
            && (flags & TYPE_MASK != EFFECT || flags & NO_COLOR_FILL == 0))
            || flags & !(TYPE_MASK | HIDDEN | OPAQUE | NO_COLOR_FILL) != 0
        {
            return Err(Error::Unsupported);
        }
        if self.layers.len() >= MAX_LAYERS {
            return Err(Error::Capacity);
        }
        if let Some(parent) = parent {
            self.owned(owner, parent)?;
        }
        self.next = self.next.checked_add(1).ok_or(Error::Capacity)?;
        let id = LayerId(self.next);
        self.layers.insert(
            id,
            Layer {
                owner,
                name: format!("{name}#{}", id.0),
                metadata,
                flags,
                handle_alive: true,
                placement: Placement {
                    parent,
                    relative_to: None,
                    position: [0.; 2],
                    matrix: [1., 0., 0., 1.],
                    crop: [0, 0, -1, -1],
                    alpha: 1.,
                    hidden: flags & HIDDEN != 0,
                    z: 0,
                    layer_stack: u32::MAX,
                    attached_to_display: parent.is_none(),
                },
            },
        );
        Ok(id)
    }

    pub(super) fn name(&self, owner: u32, id: LayerId) -> Result<&str, Error> {
        self.owned(owner, id).map(|layer| layer.name.as_str())
    }

    pub(super) fn layer_metadata(&self, owner: u32, id: LayerId) -> Result<(u32, usize), Error> {
        self.owned(owner, id)
            .map(|layer| (layer.flags, layer.metadata.len()))
    }

    pub(super) fn release(&mut self, id: LayerId) {
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.handle_alive = false;
        }
        self.collect_detached();
    }

    fn hidden_by_policy(&self, mut id: LayerId) -> bool {
        while let Some(layer) = self.layers.get(&id) {
            if layer.placement.hidden {
                return true;
            }
            if let Some(parent) = layer.placement.parent {
                id = parent;
            } else {
                return !layer.placement.attached_to_display;
            }
        }
        true
    }

    fn collect_detached(&mut self) {
        let mut gone: Vec<_> = self
            .layers
            .iter()
            .filter_map(|(&id, l)| (!l.handle_alive && l.placement.parent.is_none()).then_some(id))
            .collect();
        while let Some(id) = gone.pop() {
            if let Some(layer) = self.layers.remove(&id) {
                eprintln!("surfaceflinger: destroyed layer {:?}", layer.name);
            }
            for (&child, layer) in &mut self.layers {
                if layer.placement.parent == Some(id) {
                    layer.placement.parent = None;
                    layer.placement.attached_to_display = false;
                    if !layer.handle_alive {
                        gone.push(child);
                    }
                }
                if layer.placement.relative_to == Some(id) {
                    layer.placement.relative_to = None;
                }
            }
        }
    }

    pub(super) fn apply(
        &mut self,
        owner: u32,
        changes: Vec<(LayerId, Update)>,
    ) -> Result<(), Error> {
        // A rejected transaction leaves all placements, including unchanged
        // layers on the dependency paths, intact.
        let mut placements = BTreeMap::new();
        for (id, update) in changes {
            let current = self.owned(owner, id)?;
            let next = placements
                .entry(id)
                .or_insert_with(|| current.placement.clone());
            if let Some(parent) = update.parent {
                if let Some(parent) = parent {
                    self.owned(owner, parent)?;
                }
                next.parent = parent;
                next.attached_to_display = false;
            }
            if let Some((z, relative_to)) = update.z {
                if let Some(relative) = relative_to {
                    self.owned(owner, relative)?;
                }
                next.z = z;
                next.relative_to = relative_to;
            }
            if let Some(position) = update.position {
                next.position = position;
            }
            if let Some(matrix) = update.matrix {
                next.matrix = matrix;
            }
            if let Some(crop) = update.crop {
                next.crop = crop;
            }
            if let Some(alpha) = update.alpha {
                next.alpha = alpha;
            }
            if let Some(hidden) = update.hidden {
                next.hidden = hidden;
            }
            if let Some(layer_stack) = update.layer_stack {
                next.layer_stack = layer_stack;
            }
            if !next
                .position
                .into_iter()
                .chain(next.matrix)
                .chain([next.alpha])
                .all(f32::is_finite)
                || !(0. ..=1.).contains(&next.alpha)
            {
                return Err(Error::Invalid);
            }
        }
        for &id in placements.keys() {
            for relative in [false, true] {
                let mut cursor = Some(id);
                // The original scene is valid. Any new loop reachable here
                // cannot terminate within the number of existing objects.
                for _ in 0..=self.layers.len() {
                    let Some(node) = cursor else { break };
                    let p = placements
                        .get(&node)
                        .unwrap_or(&self.layers[&node].placement);
                    cursor = if relative { p.relative_to } else { p.parent };
                }
                if cursor.is_some() {
                    return Err(Error::Invalid);
                }
            }
        }
        for (&id, placement) in &placements {
            self.layers.get_mut(&id).expect("validated layer").placement = placement.clone();
        }
        for (id, placement) in placements {
            eprintln!(
                "surfaceflinger: updated layer {:?} position={:?} z={} crop={:?} alpha={} hidden={} hidden_by_policy={}",
                self.layers[&id].name,
                placement.position,
                placement.z,
                placement.crop,
                placement.alpha,
                placement.hidden,
                self.hidden_by_policy(id),
            );
        }
        self.collect_detached();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(scene: &mut Scene, owner: u32, parent: Option<LayerId>) -> LayerId {
        scene
            .create(
                owner,
                Creation {
                    name: "container".to_string(),
                    flags: CONTAINER | HIDDEN,
                    parent,
                    metadata: BTreeMap::from([(7, vec![3])]),
                },
            )
            .unwrap()
    }

    #[test]
    fn transaction_changes_geometry_atomically_and_validates_hierarchy() {
        let mut scene = Scene::default();
        let parent = create(&mut scene, 1, None);
        let child = create(&mut scene, 1, Some(parent));
        let move_child = || Update {
            position: Some([12., 21.]),
            hidden: Some(false),
            z: Some((7, None)),
            alpha: Some(0.5),
            crop: Some([0, 0, 100, 90]),
            ..Update::default()
        };
        assert_eq!(
            scene.apply(2, vec![(child, move_child())]),
            Err(Error::Owner)
        );
        assert_eq!(
            scene.apply(
                1,
                vec![
                    (child, move_child()),
                    (
                        parent,
                        Update {
                            parent: Some(Some(child)),
                            ..Update::default()
                        }
                    )
                ]
            ),
            Err(Error::Invalid)
        );
        assert_eq!(scene.layers[&child].placement.position, [0.; 2]);
        assert!(scene.layers[&child].placement.hidden);
        scene.apply(1, vec![(child, move_child())]).unwrap();
        let child_layer = &scene.layers[&child];
        assert_eq!(child_layer.flags, CONTAINER | HIDDEN);
        assert_eq!(child_layer.metadata[&7], [3]);
        assert_eq!(child_layer.placement.position, [12., 21.]);
        assert_eq!(child_layer.placement.parent, Some(parent));
        assert_eq!(child_layer.placement.z, 7);
        assert_eq!(child_layer.placement.alpha, 0.5);
        assert_eq!(child_layer.placement.crop, [0, 0, 100, 90]);
        assert!(!child_layer.placement.hidden);
        assert!(scene.hidden_by_policy(child));
    }

    #[test]
    fn parent_keeps_child_alive_until_detached_and_ids_are_not_recycled() {
        let mut scene = Scene::default();
        let parent = create(&mut scene, 1, None);
        let child = create(&mut scene, 1, Some(parent));
        scene.release(child);
        assert!(scene.layers.contains_key(&child));
        assert_eq!(scene.name(1, child), Err(Error::Missing));
        scene.release(parent);
        assert!(scene.layers.is_empty());
        assert_ne!(create(&mut scene, 1, None), parent);
        let other = Scene::default();
        assert_eq!(other.name(1, child), Err(Error::Missing));
    }
}
