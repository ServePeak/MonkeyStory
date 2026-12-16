//! Instance creation: sprite facing index, data-file lookup, `create`/`create_from`.

use super::*;

impl World {
    /// Pair every directional animation by name (`Enemywalk`/`EnemywalkR`,
    /// `MonkeyStandL`/`MonkeyStandR`, `MoopL`/`MoopR`, `walkl`/`walkr`). The
    /// old version only paired names containing "walk", which is why NPCs and
    /// other animated actors kept the sprite they were born with. The pairing
    /// is data-driven: no object list is involved, so a new NPC only needs the
    /// game's usual L/R suffix to be handled.
    pub fn index_facing_sprites(&mut self) {
        let mut pairs: BTreeMap<i32, (i32, i32)> = BTreeMap::new();
        // Sprite names are NOT unique: the data has several resources named
        // `WalkL`/`WalkR` (Warrior 49x64, slime 41x34, ...). A name-only map
        // paired Warrior's 60 with the slime's 500, so walking flipped its
        // collision mask from 64px to 34px and the actor dropped into the
        // platform it had been standing on. Match the opposite-side candidate
        // by the sprite's own size instead; an ambiguous same-size candidate
        // is left unpaired rather than guessed.
        let mut by_name: BTreeMap<String, Vec<i32>> = BTreeMap::new();
        for (slot, name) in self.sprite_names.iter() {
            by_name.entry(name.clone()).or_default().push(*slot);
        }
        let size = |slot: i32| self.sprites.get(&slot).map(|s| (s.width, s.height));
        let pick = |name: &str, dims: Option<(f64, f64)>| -> Option<i32> {
            let dims = dims?;
            let mut found = by_name
                .get(name)?
                .iter()
                .copied()
                .filter(|slot| size(*slot) == Some(dims));
            let first = found.next()?;
            if found.next().is_some() {
                return None;
            }
            Some(first)
        };
        let names: Vec<(i32, String)> = self
            .sprite_names
            .iter()
            .map(|(slot, name)| (*slot, name.clone()))
            .collect();
        for (slot, name) in names {
            let dims = size(slot);
            let (left, right) = if let Some(stem) = name.strip_suffix('R') {
                let left_name = format!("{stem}L");
                let left = pick(&left_name, dims).or_else(|| {
                    if stem == name {
                        None
                    } else {
                        pick(stem, dims)
                    }
                });
                match left {
                    Some(left) => (left, slot),
                    None => continue,
                }
            } else if let Some(stem) = name.strip_suffix('r') {
                let left_name = format!("{stem}l");
                match pick(&left_name, dims) {
                    Some(left) => (left, slot),
                    None => continue,
                }
            } else if let Some(stem) = name.strip_suffix('L') {
                let right_name = format!("{stem}R");
                match pick(&right_name, dims) {
                    Some(right) => (slot, right),
                    None => continue,
                }
            } else if let Some(stem) = name.strip_suffix('l') {
                let right_name = format!("{stem}r");
                match pick(&right_name, dims) {
                    Some(right) => (slot, right),
                    None => continue,
                }
            } else {
                let right_name = format!("{name}R");
                match pick(&right_name, dims) {
                    Some(right) => (slot, right),
                    None => continue,
                }
            };
            if left != right {
                pairs.insert(slot, (left, right));
            }
        }
        // Some NPCs do not follow the L/R suffix convention: the town's blue
        // mushroom uses `WalkLMu` (495) and `WalkRmush` (496). Pair the sprites
        // an object actually assigns from its own `action_sprite_set` events;
        // this is object-specific, so duplicate global names cannot cross-pair
        // it with an unrelated character.
        for def in &self.objects {
            let mut left = None;
            let mut right = None;
            for event in def.events.iter() {
                for action in &event.actions {
                    if action.name != "action_sprite_set" {
                        continue;
                    }
                    let Some(sprite) = action
                        .str_params
                        .first()
                        .and_then(|value| value.trim().parse::<i32>().ok())
                    else {
                        continue;
                    };
                    let Some(name) = self.sprite_names.get(&sprite) else {
                        continue;
                    };
                    let lower = name.to_ascii_lowercase();
                    let stem = lower.strip_prefix("walk").unwrap_or(&lower);
                    match stem.chars().next() {
                        Some('l') if left.is_none() => left = Some(sprite),
                        Some('r') if right.is_none() => right = Some(sprite),
                        _ => {}
                    }
                }
            }
            if let (Some(left), Some(right)) = (left, right) {
                if left != right && size(left) == size(right) {
                    pairs.insert(left, (left, right));
                    pairs.insert(right, (left, right));
                }
            }
        }
        self.facing_pairs = std::sync::Arc::new(pairs);
    }

    /// Directories a game data file may live in. The first entry is the
    /// persistent save directory; the rest are the places a player naturally
    /// puts a downloaded `.sav`: beside the executable, beside the `.app`
    /// bundle (the macOS extraction directory), and the working directory.
    /// Without these, a save dropped next to MonkeyStory.app was invisible to
    /// the Load prompt even though `file_exists` was called on it.
    fn data_file_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = vec![self.audio_dir.clone()];
        if let Ok(exe) = std::env::current_exe() {
            let mut dir = exe.parent().map(Path::to_path_buf);
            for _ in 0..4 {
                let Some(d) = dir else { break };
                dirs.push(d.clone());
                dir = d.parent().map(Path::to_path_buf);
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            dirs.push(cwd);
        }
        let mut seen = std::collections::BTreeSet::new();
        dirs.retain(|d| seen.insert(d.clone()));
        dirs
    }

    /// Resolve a game data file (`game_load`, `file_exists`) in the same order
    /// the player would look for it. Only existing files count, and the name
    /// is used exactly as typed: the runner's `file_exists` is
    /// `GetFileAttributesA` on the literal argument (`FUN_0040adc0` via
    /// `table_00560498`), so it never appends `.sav`.
    pub fn find_data_file(&self, name: &str) -> Option<PathBuf> {
        if name.trim().is_empty() {
            return None;
        }
        self.data_file_dirs()
            .iter()
            .map(|dir| dir.join(name))
            .find(|path| crate::save::file_present(path))
    }

    /// No-op, kept only so callers/tests can pin the spawn coordinate.
    ///
    /// The runner does not settle spawns: its instance constructor
    /// (`004ab45c`) copies the spawn x/y, zeroes the speeds, computes the bbox
    /// and marks the instance alive — nothing lifts it out of a solid. The GML
    /// dump has no `place_free`, `move_contact_solid` or `move_contact_all`,
    /// and every `action_move_contact` is in a Collision/Step event, never in
    /// Create. An earlier port heuristic searched up to 96px upward for a free
    /// row and rewrote `y`/`yprevious`/`ystart`; that invented a runner
    /// behaviour and moved overlapping spawns (including the old enemy-solid
    /// case) away from their authored coordinates. Keep the entry point so the
    /// regression tests can call the same surface the spawners used, but never
    /// change the instance.
    pub fn settle_spawned_actor(&mut self, _id: i32) {}

    /// The sub-image count of the sprite an INSTANCE draws (its own
    /// `sprite_index`, or the nearest ancestor's when it has none). Used by the
    /// animation advance, which is per instance. An instance with no sprite
    /// never wraps (the runner skips the advance).
    pub fn sprite_frame_count(&self, id: i32) -> f64 {
        let Some(inst) = self.get_ref(id) else {
            return 0.0;
        };
        self.sprite_frame_count_for(inst)
    }

    /// `sprite_frame_count` for an instance already in hand (the animation
    /// pass iterates the instance vector, so it should not re-resolve the id).
    /// An instance whose own `sprite_index` is -1 draws its parent's sprite
    /// (`sprite_of`), so an inherited-sprite child still advances and fires
    /// Animation End.
    pub fn sprite_frame_count_for(&self, inst: &Instance) -> f64 {
        let sprite = self.sprite_of(inst);
        self.frames_of_sprite(sprite)
    }

    /// The sub-image count of a SPRITE SLOT, for the draw_* builtins whose
    /// first argument is a sprite index rather than an instance.
    pub fn frames_of_sprite(&self, sprite: i32) -> f64 {
        if sprite < 0 {
            return 0.0;
        }
        self.sprites
            .get(&sprite)
            .map(|s| s.frames as f64)
            .unwrap_or(0.0)
    }

    /// Create one instance of `object` at its start position; returns its id.
    pub fn create(&mut self, object: usize) -> i32 {
        let id = self.next_id;
        self.next_id += 1;
        let mut inst = Instance::new(id, object);
        if let Some(def) = self.objects.get(object) {
            inst.depth = def.depth;
            inst.visible = def.visible;
            inst.solid = def.solid;
            inst.persistent = def.persistent;
            // `sprite_index` starts as the object's own sprite (which is -1 when
            // it has none, even if a parent does). The draw walks the parent
            // chain when it is -1, but the *variable* is the object's own value,
            // and the game sets it constantly: facing, attacking, animating.
            inst.sprite_index = def.sprite;
        }
        self.invalidate_box(id);
        self.id_index.insert(id, self.instances.len());
        if self.object_ids.len() <= object {
            self.object_ids.resize(object + 1, Vec::new());
        }
        self.object_ids[object].push(id);
        self.index_tree_id(id, object, self.instances.len() as u32);
        self.instances.push(inst);
        id
    }

    /// File `id` under `object` and every ancestor object, so a query for a
    /// parent is one bucket read. The parent chain is the same one
    /// `object_matches` walks; guards against a malformed cyclic hierarchy.
    fn index_tree_id(&mut self, id: i32, object: usize, slot: u32) {
        if self.tree_ids.len() <= object {
            self.tree_ids.resize(object + 1, Vec::new());
            self.tree_slots.resize(object + 1, Vec::new());
        }
        self.tree_ids[object].push(id);
        self.tree_slots[object].push(slot);
        let mut o = self.objects.get(object).map(|d| d.parent).unwrap_or(-1);
        let mut guard = 0;
        while o >= 0 && guard < 64 {
            guard += 1;
            let parent = o as usize;
            if parent >= self.objects.len() {
                break;
            }
            if self.tree_ids.len() <= parent {
                self.tree_ids.resize(parent + 1, Vec::new());
                self.tree_slots.resize(parent + 1, Vec::new());
            }
            self.tree_ids[parent].push(id);
            self.tree_slots[parent].push(slot);
            o = self.objects[parent].parent;
        }
    }

    /// Rebuild the id → slot lookup after the instance vector is reordered or
    /// filtered. Every caller also invalidates the bbox cache.
    pub(super) fn rebuild_id_index(&mut self) {
        self.id_index.clear();
        self.object_ids.clear();
        self.tree_ids.clear();
        self.tree_slots.clear();
        // The tree buckets are filled after the loop: `index_tree_id` needs
        // `&mut self` while `self.instances` is borrowed here.
        let mut tree = Vec::with_capacity(self.instances.len());
        for (slot, inst) in self.instances.iter().enumerate() {
            self.id_index.insert(inst.id, slot);
            if self.object_ids.len() <= inst.object {
                self.object_ids.resize(inst.object + 1, Vec::new());
            }
            self.object_ids[inst.object].push(inst.id);
            tree.push((inst.id, inst.object, slot as u32));
        }
        for (id, object, slot) in tree {
            self.index_tree_id(id, object, slot);
        }
        self.self_slot
            .set(self.id_index.get(&self.self_id).copied());
    }

    /// Create an instance and give it the creator's UI plane. A window root
    /// (a negative-depth instance created from outside a window) starts a new
    /// plane; every component it creates inherits that plane, including the
    /// buttons a later alarm adds. This is the draw-order grouping for windows:
    /// the whole newer window is above the whole older one, not interleaved by
    /// the children's individual -12/-14 depths.
    pub fn create_from(&mut self, object: usize, parent: i32) -> i32 {
        let parent_group = self.get_ref(parent).map(|p| p.ui_group).unwrap_or(0);
        let depth = self.objects.get(object).map(|d| d.depth).unwrap_or(0.0);
        let root = parent_group == 0 && (-15.0..=-9.0).contains(&depth);
        let group = if root {
            let g = self.next_ui_group;
            self.next_ui_group += 1;
            g
        } else {
            parent_group
        };
        let id = self.create(object);
        if group != 0 {
            if let Ok(mut inst) = self.get(id) {
                inst.ui_group = group;
            }
        }
        id
    }
}
