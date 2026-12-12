//! View variables (`view_xview[n]` etc.) and who-resolution for the GML host.

use super::*;

impl World {
    /// Resolve `who` to an instance id.
    pub(super) fn who(&self, who: Who) -> i32 {
        match who {
            Who::Self_ => self.self_id,
            Who::Other => self.other_id,
            // Global accesses are intercepted before this resolver; id 0 is
            // the room-creation scope if one ever reaches it.
            Who::Global => 0,
        }
    }

    /// Instances of an object and its descendants — what `with (object)` means.
    /// A room-level or view variable, if `name` is one.
    ///
    /// The runner's variable table (the string block at file offset 0x122864)
    /// lists exactly these names; `room_set_view` at 0x0057045c is what fixes
    /// the field each one maps to.
    pub(super) fn view_var(&self, name: &str, index: Option<u32>) -> Option<Value> {
        // The runner's accessors clamp every index outside 0..7 to view 0, not
        // to a zero answer. The same clamp is used by the setters below.
        let i = index.unwrap_or(0) as usize;
        let i = if i < self.views.list.len() { i } else { 0 };
        let v = self.views.list.get(i);
        Some(match name {
            "view_enabled" => Value::Real(if self.views.enabled { 1.0 } else { 0.0 }),
            "view_current" => Value::Real(self.views.current as f64),
            "view_visible" => Value::Real(if v.map(|v| v.visible).unwrap_or(false) {
                1.0
            } else {
                0.0
            }),
            "view_xview" => Value::Real(v.map(|v| v.xview).unwrap_or(0) as f64),
            "view_yview" => Value::Real(v.map(|v| v.yview).unwrap_or(0) as f64),
            "view_wview" => Value::Real(v.map(|v| v.wview).unwrap_or(0) as f64),
            "view_hview" => Value::Real(v.map(|v| v.hview).unwrap_or(0) as f64),
            "view_xport" => Value::Real(v.map(|v| v.xport).unwrap_or(0) as f64),
            "view_yport" => Value::Real(v.map(|v| v.yport).unwrap_or(0) as f64),
            "view_wport" => Value::Real(v.map(|v| v.wport).unwrap_or(0) as f64),
            "view_hport" => Value::Real(v.map(|v| v.hport).unwrap_or(0) as f64),
            "view_angle" => Value::Real(v.map(|v| v.angle).unwrap_or(0.0)),
            "view_hborder" => Value::Real(v.map(|v| v.hborder).unwrap_or(0) as f64),
            "view_vborder" => Value::Real(v.map(|v| v.vborder).unwrap_or(0) as f64),
            "view_hspeed" => Value::Real(v.map(|v| v.hspeed).unwrap_or(0) as f64),
            "view_vspeed" => Value::Real(v.map(|v| v.vspeed).unwrap_or(0) as f64),
            "view_object" => Value::Real(v.map(|v| v.object).unwrap_or(-1) as f64),
            _ => return None,
        })
    }

    /// Write a room-level or view variable. Returns false when the name is not
    /// one, so the caller falls through to the instance's own variables.
    pub(super) fn set_view_var(&mut self, name: &str, index: Option<u32>, value: f64) -> bool {
        if name == "view_enabled" {
            self.views.enabled = value >= 0.5;
            return true;
        }
        if name == "view_current" {
            // view_current is read-only in the runner.
            return true;
        }
        let i = index.unwrap_or(0) as usize;
        let i = if i < self.views.list.len() { i } else { 0 };
        if self.views.list.is_empty() {
            return false;
        }
        let v = &mut self.views.list[i];
        let n = value as i32;
        match name {
            "view_visible" => v.visible = value >= 0.5,
            "view_xview" => v.xview = n,
            "view_yview" => v.yview = n,
            "view_wview" => v.wview = n,
            "view_hview" => v.hview = n,
            "view_xport" => v.xport = n,
            "view_yport" => v.yport = n,
            "view_wport" => v.wport = n,
            "view_hport" => v.hport = n,
            "view_angle" => v.angle = value,
            "view_hborder" => v.hborder = n,
            "view_vborder" => v.vborder = n,
            "view_hspeed" => v.hspeed = n,
            "view_vspeed" => v.vspeed = n,
            "view_object" => v.object = n,
            _ => return false,
        }
        true
    }

    /// Advance the room's views by one step, following the object each names.
    /// `FUN_004beca4` is called by `FUN_004bf830` after the Draw events and
    /// before the draw list is presented. The object lookup is parent-inclusive
    /// for an object index, and exact for a concrete instance id (>= 100000),
    /// which is what the runner's two branches do.
    pub fn update_views(&mut self) {
        let (w, h) = (self.room_width as i32, self.room_height as i32);
        let targets: std::collections::BTreeMap<i32, Option<(f64, f64)>> = self
            .views
            .list
            .iter()
            .map(|v| (v.object, self.view_target(v.object)))
            .collect();
        crate::view::update(&mut self.views, w, h, &|object| {
            targets.get(&object).copied().flatten()
        });
    }

    fn view_target(&self, object: i32) -> Option<(f64, f64)> {
        if object < 0 {
            return None;
        }
        let found = if object >= 100_000 {
            self.live().find(|i| i.id == object)
        } else {
            // The tree bucket already holds this object's instances in
            // creation order, so its first live entry is exactly the
            // instance the live scan found — without walking the room.
            self.first_of_object(object as usize)
                .and_then(|id| self.get_ref(id))
        };
        found.map(|i| (i.x, i.y))
    }
}
