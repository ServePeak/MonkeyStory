//! Collision geometry queries on `World`: exact mask tests behind the phase's broad phase.

use super::*;

impl World {
    /// Would `id` collide if it stood at `(x, y)`? `against_all` is the DnD
    /// "against: all objects" flag; otherwise only solid instances count, which
    /// is what `FUN_004e4c88` checks. The caller is never its own obstacle.
    ///
    /// The test is the runner's precise one: bbox first, then the sprite mask.
    /// The bbox-only version stopped `action_move_contact` as soon as a corner
    /// of the caller's box touched a platform, which is what left enemies
    /// clinging to platform corners instead of walking off them.
    pub fn collides_at(&self, id: i32, x: f64, y: f64, against_all: bool) -> bool {
        let Some(me) = self.get_ref(id) else {
            return false;
        };
        let Some(probe) = self.mask_box_at(me, x, y) else {
            return false;
        };
        for other in self.live() {
            if other.id == id {
                continue;
            }
            if !against_all && !other.solid {
                continue;
            }
            // The solid flag answers "can this block movement", but the game's
            // new base classes say enemies do not physically collide with one
            // another or with the player. `action_move_contact` and `place_free`
            // both come through here; without this check a landing enemy would
            // stop on top of another solid enemy, and the player would be
            // blocked by an invisible Nubv2.
            if let Some(table) = &self.collision_table {
                if table.class_blocks(me.object, other.object) {
                    continue;
                }
            }
            // `other` is tested at its own position, so the per-frame id cache
            // has the exact box already; recomputing the origin-adjusted mask
            // edges for every candidate was the frame's hottest collision cost.
            let Some(b) = self.bbox_of(other.id) else {
                continue;
            };
            if probe.overlaps(&b) && self.masks_overlap_at(me, x, y, other, other.x, other.y) {
                return true;
            }
        }
        false
    }

    /// `place_free`: is there no SOLID instance at `(x, y)`? This is the
    /// object-0 branch of `action_if_empty` (`FUN_004e4948`), which the game
    /// uses for ground/ledge checks.
    pub fn place_free_at(&self, id: i32, x: f64, y: f64) -> bool {
        !self.collides_at(id, x, y, false)
    }

    /// `place_empty`: is there no instance at all at `(x, y)`? This is the
    /// non-zero branch of `action_if_empty` (`FUN_004e48b4`). The runner does
    /// not filter this by the action's object argument; it tests every live
    /// instance.
    pub fn place_empty_at(&self, id: i32, x: f64, y: f64) -> bool {
        !self.collides_at(id, x, y, true)
    }

    /// The caller's box moved to `(x, y)`, tested against instances of `object`
    /// (-3 for any). This is `place_meeting`: the same precise test the runner's
    /// `0x4ad1a0` / `0x4ac734` cores use.
    pub fn meeting_at(&self, caller: i32, x: f64, y: f64, object: i32) -> bool {
        let Some(inst) = self.get_ref(caller) else {
            return false;
        };
        let Some(mine) = self.mask_box_at(inst, x, y) else {
            return false;
        };
        // Candidate ids: the ancestor bucket for an object query (creation
        // order, descendants included — the same set `object_matches`
        // walked for, without scanning every live instance per call), the
        // cached box list for -3, and the single id for a concrete
        // instance-id query (>= 100000). Other negatives select nothing.
        if object >= 100_000 {
            if object == caller {
                return false;
            }
            let Some(b) = self.bbox_of(object) else {
                return false;
            };
            if !mine.overlaps(&b) {
                return false;
            }
            let Some(other) = self.get_ref(object) else {
                return false;
            };
            return self.masks_overlap_at(inst, x, y, other, other.x, other.y);
        }
        if object == -3 {
            for (oid, b) in self.boxes().iter() {
                let oid = *oid;
                if oid == caller || !mine.overlaps(b) {
                    continue;
                }
                if let Some(other) = self.get_ref(oid) {
                    if other.alive && self.masks_overlap_at(inst, x, y, other, other.x, other.y) {
                        return true;
                    }
                }
            }
            return false;
        }
        if object < 0 {
            return false;
        }
        let Some(bucket) = self.tree_ids.get(object as usize) else {
            return false;
        };
        for &oid in bucket {
            if oid == caller {
                continue;
            }
            let Some(other) = self.get_ref(oid) else {
                continue;
            };
            if !other.alive {
                continue;
            }
            let Some(b) = self.box_of(oid).or_else(|| self.bbox_of(oid)) else {
                continue;
            };
            if mine.overlaps(&b) && self.masks_overlap_at(inst, x, y, other, other.x, other.y) {
                return true;
            }
        }
        false
    }

    /// The mask record an instance uses for its current sub-image. A sprite
    /// with `transparent` masks has one per frame; `FUN_004a4d84` converts the
    /// frame index with `% frame_count`, and the value it receives comes from
    /// `FUN_004238e8` — floor, not round (0x004034a4 switches x87 to
    /// truncation, then negative values decrement). The renderer also picks
    /// `subimg.floor()`, so rounding here tested a different frame's mask than
    /// the one drawn.
    pub(super) fn mask_for<'a>(
        &self,
        inst: &Instance,
        info: &'a SpriteInfo,
    ) -> Option<&'a MaskData> {
        if info.masks.len() <= 1 {
            return info.masks.first();
        }
        let frame = inst.image_index.floor() as i64;
        let index = frame.rem_euclid(info.masks.len() as i64) as usize;
        info.masks.get(index).or_else(|| info.masks.first())
    }

    /// Is `(x, y)` inside this instance's precise mouse mask? The runner's
    /// `FUN_004ac734(inst, 1, ..., mouse_x, mouse_y)` takes the bbox branch and
    /// then tests the current frame's mask; the port used to stop at the bbox,
    /// so clicks in a sprite's transparent corner still hit the instance.
    /// Is `(x, y)` inside this instance's precise mouse mask? The cached
    /// broad-phase box arrives with the call; a sprite with no mask record
    /// keeps the box answer, matching the runner's fallback.
    pub(super) fn point_in_instance_box(
        &self,
        inst: &Instance,
        x: f64,
        y: f64,
        box2: &crate::collision::Box2,
    ) -> bool {
        if x < box2.left || x > box2.right || y < box2.top || y > box2.bottom {
            return false;
        }
        let sprite = self.mask_of(inst);
        let Some(info) = self.sprites.get(&sprite) else {
            return true;
        };
        let Some(mask) = self.mask_for(inst, info) else {
            return true;
        };
        if mask.width == 0 || mask.height == 0 || mask.pixels.len() != mask.width * mask.height {
            return true;
        }
        let xs = inst.image_xscale;
        let ys = inst.image_yscale;
        if xs == 0.0 || ys == 0.0 {
            return false;
        }
        // The pixel grid is indexed from the sprite's top-left corner. The
        // mask bbox (left/top/right/bottom) is only the broad-phase rectangle;
        // subtracting it here shifted the ink of sprites whose mask starts
        // below/right of their origin (the teleporter's plate) out of reach.
        let px = (x - inst.x) / xs + info.xorigin;
        let py = (y - inst.y) / ys + info.yorigin;
        if px < 0.0 || py < 0.0 || px >= mask.width as f64 || py >= mask.height as f64 {
            return false;
        }
        let ix = px.floor() as usize;
        let iy = py.floor() as usize;
        mask.pixels.has(iy * mask.width + ix)
    }

    /// The pixel half of a collision test: `a` is placed at `(ax, ay)`.
    /// Missing masks fall back to the bbox result (true), matching the
    /// runner's "no mask means the broad phase decides" path.
    fn masks_overlap_at(
        &self,
        a: &Instance,
        ax: f64,
        ay: f64,
        b: &Instance,
        bx: f64,
        by: f64,
    ) -> bool {
        let (sa, sb) = (self.mask_of(a), self.mask_of(b));
        let (Some(ma), Some(mb)) = (self.sprites.get(&sa), self.sprites.get(&sb)) else {
            return true;
        };
        let (Some(ka), Some(kb)) = (self.mask_for(a, ma), self.mask_for(b, mb)) else {
            return true;
        };
        if ka.pixels.len() != ka.width * ka.height || kb.pixels.len() != kb.width * kb.height {
            return true;
        }
        let (axs, ays) = (a.image_xscale, a.image_yscale);
        let (bxs, bys) = (b.image_xscale, b.image_yscale);
        if axs == 0.0 || ays == 0.0 || bxs == 0.0 || bys == 0.0 {
            return false;
        }
        // World-space mask boxes. The pixel arrays are in sprite coordinates,
        // indexed from the sprite's top-left corner, so the overlap is walked
        // in world space and each coordinate is mapped back through the
        // instance's own position/scale/origin. Mask bbox offsets are NOT a
        // pixel-array origin: teleshaper's bbox starts at (7,122) inside a
        // 65x136 pixel grid.
        // A mask's bbox offsets are in sprite pixel-array coordinates
        // (FUN_004aa958 subtracts the sprite origin from every edge), so
        // world space is `position + (offset - origin) * scale`. The pixel
        // indices below add the origin back when mapping a world coordinate
        // to the pixel array; the scan window must use the same convention,
        // or a non-zero origin shifts the tested pixels away from the real
        // ink and overlaps are missed.
        let abox = crate::collision::Box2 {
            left: ax + (ka.left - ma.xorigin) * axs,
            top: ay + (ka.top - ma.yorigin) * ays,
            right: ax + (ka.right + 1.0 - ma.xorigin) * axs,
            bottom: ay + (ka.bottom + 1.0 - ma.yorigin) * ays,
        };
        let bbox = crate::collision::Box2 {
            left: bx + (kb.left - mb.xorigin) * bxs,
            top: by + (kb.top - mb.yorigin) * bys,
            right: bx + (kb.right + 1.0 - mb.xorigin) * bxs,
            bottom: by + (kb.bottom + 1.0 - mb.yorigin) * bys,
        };
        let x0 = abox.left.max(bbox.left).ceil();
        let y0 = abox.top.max(bbox.top).ceil();
        let x1 = abox.right.min(bbox.right).floor();
        let y1 = abox.bottom.min(bbox.bottom).floor();
        if x1 < x0 || y1 < y0 {
            return false;
        }
        // Word-parallel fast path (pass 22): with unit positive scales the
        // world->pixel mapping advances by exactly one pixel per world
        // step on both masks, so each row is a constant-offset bit range
        // in the flat packed streams. Only taken when the whole scan
        // rectangle lies inside both pixel arrays; anywhere else (scaled,
        // flipped, or spilling past an edge) the scalar walk below runs
        // unchanged, including its out-of-edge index semantics.
        if axs == 1.0
            && ays == 1.0
            && bxs == 1.0
            && bys == 1.0
            && ka.width > 0
            && kb.width > 0
            && ka.height > 0
            && kb.height > 0
        {
            let row_a0 = ((y0 - ay) / ays + ma.yorigin).floor() as i64;
            let row_b0 = ((y0 - by) / bys + mb.yorigin).floor() as i64;
            let col_a0 = ((x0 - ax) / axs + ma.xorigin).floor() as i64;
            let col_b0 = ((x0 - bx) / bxs + mb.xorigin).floor() as i64;
            let rows = (y1 - y0) as i64 + 1;
            let cols = (x1 - x0) as i64 + 1;
            if row_a0 >= 0
                && row_b0 >= 0
                && col_a0 >= 0
                && col_b0 >= 0
                && row_a0 + rows <= ka.height as i64
                && row_b0 + rows <= kb.height as i64
                && col_a0 + cols <= ka.width as i64
                && col_b0 + cols <= kb.width as i64
            {
                let wa = ka.width as i64;
                let wb = kb.width as i64;
                for r in 0..rows {
                    let base_a = ((row_a0 + r) * wa + col_a0) as usize;
                    let base_b = ((row_b0 + r) * wb + col_b0) as usize;
                    if ka
                        .pixels
                        .overlaps_bits(base_a, &kb.pixels, base_b, cols as usize)
                    {
                        return true;
                    }
                }
                return false;
            }
        }
        let mut y = y0;
        while y <= y1 {
            // Row terms are constant across the row: hoisting them out of
            // the pixel loop drops two divisions and two floors per pixel.
            // The arithmetic is identical (same operands, same order), so
            // the tested pixels are unchanged.
            let row_a = ((y - ay) / ays + ma.yorigin).floor() as i64 * ka.width as i64;
            let row_b = ((y - by) / bys + mb.yorigin).floor() as i64 * kb.width as i64;
            let mut x = x0;
            while x <= x1 {
                let ia = (row_a + ((x - ax) / axs + ma.xorigin).floor() as i64) as isize;
                let ib = (row_b + ((x - bx) / bxs + mb.xorigin).floor() as i64) as isize;
                if ia >= 0
                    && ib >= 0
                    && (ia as usize) < ka.pixels.len()
                    && (ib as usize) < kb.pixels.len()
                    && ka.pixels.has(ia as usize)
                    && kb.pixels.has(ib as usize)
                {
                    return true;
                }
                x += 1.0;
            }
            y += 1.0;
        }
        false
    }

    /// The full test: boxes first, then masks.
    pub fn collides(&self, a: i32, b: i32) -> bool {
        let (Some(box_a), Some(box_b)) = (self.bbox_of(a), self.bbox_of(b)) else {
            return false;
        };
        if !box_a.overlaps(&box_b) {
            return false;
        }
        let (Some(inst_a), Some(inst_b)) = (self.get_ref(a), self.get_ref(b)) else {
            return false;
        };
        self.masks_overlap_at(inst_a, inst_a.x, inst_a.y, inst_b, inst_b.x, inst_b.y)
    }

    /// `action_if_object`: is there an instance of `object` (an object index, an
    /// instance id, or -3 for any) whose mask collides with the caller's?
    pub fn object_colliding_with(&self, caller: i32, object: i32) -> bool {
        // Iterate the candidates in place instead of collecting them first:
        // `any` usually answers on an early hit, and the full-room `-3`
        // case used to copy every live id just to test the first.
        if object == -3 {
            return self
                .live()
                .any(|i| i.id != caller && self.collides(caller, i.id));
        }
        if object < 100000 {
            // In place over the bucket (dead records filtered by slot),
            // not a clone: `action_if_object` runs inside Step events,
            // and `any` usually stops on the first hit.
            let bucket = self.tree_ids.get(object as usize);
            let slots = self.tree_slots.get(object as usize);
            let Some(bucket) = bucket else { return false };
            let slots: &[u32] = slots.map(|v| v.as_slice()).unwrap_or(&[]);
            if self.dead_records {
                for (&id, &slot) in bucket.iter().zip(slots.iter()) {
                    if id == caller {
                        continue;
                    }
                    if let Some(inst) = self.instances.get(slot as usize) {
                        if inst.id == id && inst.alive && self.collides(caller, id) {
                            return true;
                        }
                    }
                }
                return false;
            }
            return bucket
                .iter()
                .any(|&id| id != caller && self.collides(caller, id));
        }
        object != caller && self.collides(caller, object)
    }
}
