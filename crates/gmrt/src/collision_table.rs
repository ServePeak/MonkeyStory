//! The collision reference table.
//!
//! The runner does not test every overlapping pair of instances. Its collision
//! phase walks an object-pair table that the loader builds from the game's
//! object records. The port used to rediscover that table every frame from the
//! objects' Collision events, which made the rule easy to drift: an enemy that
//! happened to be solid was treated as a collider for every solid actor around
//! it.
//!
//! This module turns the object records into one table per game, shared by
//! every room world:
//! - the normal pair rule is still the data's registered `4/<object>` event;
//! - objects are also given a collision class;
//! - the `Enemy` base class blocks Enemy<->Enemy and Enemy<->Player pairs, even
//!   if a later record adds such an event.
//!
//! The class table is deliberately small. It is a policy layer over the
//! data-driven pairs, not a replacement for them: World/platform pairs keep the
//! events that the game ships, so an enemy still collides with the walls and
//! blocks its own events name.

use crate::world::ObjectDef;

/// The collision class an object belongs to. This is the port's base class for
/// collision policy; the game's object definitions do not carry one explicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionClass {
    Player,
    Enemy,
    Other,
}

impl CollisionClass {
    fn blocks(self, other: CollisionClass) -> bool {
        matches!(
            (self, other),
            (CollisionClass::Enemy, CollisionClass::Enemy)
                | (CollisionClass::Enemy, CollisionClass::Player)
                | (CollisionClass::Player, CollisionClass::Enemy)
        )
    }
}

/// A symmetric object-pair reference table, stored as a bitset.
#[derive(Debug, Clone)]
pub struct CollisionTable {
    n: usize,
    classes: Vec<CollisionClass>,
    bits: Vec<u64>,
    /// Objects that `allows` no pair (cached at build: one O(n^2) scan
    /// here instead of one per collision phase).
    inert: std::collections::HashSet<usize>,
}

impl CollisionTable {
    /// Build the table from the object definitions the runtime holds.
    ///
    /// Instead of checking all `n*n` object pairs, walk each object's inherited
    /// Collision events. An event `4/k` means "this object collides with object
    /// k"; because a collision event on `k` also covers k's descendants (the
    /// runner walks the other object's parent chain), seed those too.
    pub fn from_defs(objects: &[ObjectDef]) -> Self {
        let n = objects.len();
        let classes: Vec<CollisionClass> = (0..n).map(|i| class_of(objects, i)).collect();
        let mut table = CollisionTable {
            n,
            classes,
            bits: vec![0; (n * n).div_ceil(64)],
            inert: std::collections::HashSet::new(),
        };
        // Descendant lists are needed for the "event names an ancestor" rule.
        let mut descendants: Vec<Vec<usize>> = vec![Vec::new(); n];
        for child in 0..n {
            let mut parent = objects.get(child).map(|d| d.parent).unwrap_or(-1);
            let mut guard = 0;
            while parent >= 0 {
                if guard > 64 {
                    break;
                }
                guard += 1;
                let p = parent as usize;
                if p >= n {
                    break;
                }
                descendants[p].push(child);
                parent = objects.get(p).map(|d| d.parent).unwrap_or(-1);
            }
        }
        for owner in 0..n {
            let mut current = Some(owner);
            let mut guard = 0;
            while let Some(o) = current {
                if guard > 64 {
                    break;
                }
                guard += 1;
                let Some(def) = objects.get(o) else { break };
                for event in def.events.iter().filter(|e| e.group == 4 && e.kind >= 0) {
                    let kind = event.kind as usize;
                    if kind >= n {
                        continue;
                    }
                    table.set(owner, kind);
                    table.set(kind, owner);
                    for &child in &descendants[kind] {
                        table.set(owner, child);
                        table.set(child, owner);
                    }
                }
                current = if def.parent >= 0 {
                    Some(def.parent as usize)
                } else {
                    None
                };
            }
        }
        for object in 0..n {
            if !table.has_partner(object) {
                table.inert.insert(object);
            }
        }
        table
    }

    /// Objects that can never collide with anything (see `has_partner`).
    pub fn inert_objects(&self) -> &std::collections::HashSet<usize> {
        &self.inert
    }

    /// Whether the collision-class policy forbids this object pair. This is
    /// separate from `allows`: solid queries (`place_free`,
    /// `action_move_contact`) use the solid flag, not the event pair, but they
    /// must still obey the same Enemy<->Enemy / Enemy<->Player exclusion.
    pub fn class_blocks(&self, a: usize, b: usize) -> bool {
        match (self.classes.get(a), self.classes.get(b)) {
            (Some(a), Some(b)) => a.blocks(*b),
            _ => false,
        }
    }

    /// Whether the object pair is in the runner's collision table.
    pub fn allows(&self, a: usize, b: usize) -> bool {
        if a >= self.n || b >= self.n {
            return false;
        }
        // The class policy is applied after the data-driven pair bits, so a
        // later object record cannot re-enable Enemy<->Enemy or Enemy<->Player.
        if self.class_blocks(a, b) {
            return false;
        }
        let at = a * self.n + b;
        self.bits[at / 64] & (1u64 << (at % 64)) != 0
    }

    /// Whether this object can collide with anything at all (itself
    /// included) under the full pair rule. Instances of objects with no
    /// partner can never enqueue a pair, so the collision phase skips
    /// putting them in the grid. Computed once per call; the table is
    /// small (n ~ 1000) and callers cache the result per phase.
    pub fn has_partner(&self, a: usize) -> bool {
        if a >= self.n {
            return false;
        }
        (0..self.n).any(|b| self.allows(a, b))
    }

    /// The class assigned to an object slot, for diagnostics and tests.
    pub fn class_of(&self, object: usize) -> Option<CollisionClass> {
        self.classes.get(object).copied()
    }

    fn set(&mut self, a: usize, b: usize) {
        let at = a * self.n + b;
        self.bits[at / 64] |= 1u64 << (at % 64);
    }
}

/// Objects that predate the game's `basemonster` parent. The later enemies
/// inherit the collision class through object 922; these few early records have
/// no parent, so they need the same class explicitly.
const EARLY_ENEMIES: &[&str] = &["NUB!!!!!", "Nubv2", "bombban", "CurseEye", "ZLups"];

fn class_of(objects: &[ObjectDef], object: usize) -> CollisionClass {
    let Some(def) = objects.get(object) else {
        return CollisionClass::Other;
    };
    if def.name == "Monkey" {
        return CollisionClass::Player;
    }
    if is_enemy(objects, object) {
        return CollisionClass::Enemy;
    }
    CollisionClass::Other
}

fn is_enemy(objects: &[ObjectDef], object: usize) -> bool {
    let Some(def) = objects.get(object) else {
        return false;
    };
    if EARLY_ENEMIES.contains(&def.name.as_str()) {
        return true;
    }
    let mut current = object;
    let mut guard = 0;
    while let Some(def) = objects.get(current) {
        if guard > 64 {
            break;
        }
        guard += 1;
        if def.name == "basemonster" {
            return true;
        }
        let parent = def.parent;
        if parent < 0 {
            break;
        }
        current = parent as usize;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use gmdata::object::Event;

    fn obj(name: &str, parent: i32, solid: bool, events: Vec<(u32, i32)>) -> ObjectDef {
        ObjectDef {
            name: name.into(),
            parent,
            sprite: -1,
            mask: -1,
            depth: 0.0,
            solid,
            visible: true,
            persistent: false,
            events: events
                .into_iter()
                .map(|(group, kind)| Event {
                    group,
                    kind,
                    actions: vec![],
                })
                .collect::<Vec<_>>()
                .into(),
        }
    }

    /// Kills: treating "either instance is solid" as a collision pair. The
    /// player and Nubv2 are both solid; they still must not be in the table.
    #[test]
    fn the_player_and_an_enemy_are_not_a_pair() {
        let defs = vec![
            obj("Monkey", -1, true, vec![(4, 3)]),
            obj("Nubv2", -1, true, vec![(4, 3)]),
        ];
        let table = CollisionTable::from_defs(&defs);
        assert_eq!(table.class_of(0), Some(CollisionClass::Player));
        assert_eq!(table.class_of(1), Some(CollisionClass::Enemy));
        assert!(!table.allows(0, 1));
        assert!(!table.allows(1, 0));
    }

    /// Kills: requiring per-object pair entries for every enemy type. The
    /// `basemonster` base class makes every child Enemy, and two enemies are
    /// never a pair even when they share a collision event with the wall.
    #[test]
    fn every_basemonster_child_is_enemy_and_enemies_do_not_pair() {
        let defs = vec![
            obj("basemonster", -1, false, vec![(4, 3)]),
            obj("Warrior", 0, true, vec![(4, 3)]),
            obj("Mage", 0, true, vec![(4, 3)]),
            obj("Wall", -1, true, vec![]),
        ];
        let table = CollisionTable::from_defs(&defs);
        assert_eq!(table.class_of(1), Some(CollisionClass::Enemy));
        assert_eq!(table.class_of(2), Some(CollisionClass::Enemy));
        assert!(!table.allows(1, 2), "two enemies are not a collision pair");
        assert!(
            table.allows(1, 3),
            "an enemy still pairs with the wall its event names"
        );
    }

    /// The policy does not erase the data's world pairs: a wall/block event
    /// remains in the table.
    #[test]
    fn an_enemy_still_collides_with_the_world_it_registers() {
        let defs = vec![
            obj("Wall", -1, true, vec![]),
            obj("Nubv2", -1, true, vec![(4, 0)]),
        ];
        let table = CollisionTable::from_defs(&defs);
        assert!(table.allows(0, 1));
        assert!(table.allows(1, 0));
    }
}
