//! The instance and the variables the runner exposes on it.
//!
//! Field offsets are from `instance-fields.md`, derived from the accessors
//! GameMaker itself calls: x +0x50, y +0x58, xprevious +0x70, yprevious +0x78,
//! image_index +0x10, image_speed +0x18, alarms +0xd4 (twelve), destroyed +0x108.
//! The values live here as plain fields; accessor names map onto them.

use gmvm::value::Value;

/// The runner keeps twelve alarms.
pub const ALARM_COUNT: usize = 12;

/// The runner's near-integer snap. `FUN_004aade8` (the direction/speed
/// refresh) snaps both values, and `FUN_004aafe0` (the component refresh)
/// snaps `hspeed`/`vspeed`, whenever the value is within the inline 80-bit
/// `0.0001` at `0x4aafd4` and `0x4ab0e4`. `cos(90°)` is `6.1e-17`, so a
/// cardinal direction leaves the other axis at exactly `+0.0`; without the
/// snap the port's trig residue is `3.06e-16`.
const SNAP_EPSILON: f64 = 0.0001;

fn snap_to_integer(v: f64) -> f64 {
    let rounded = v.round();
    if (v - rounded).abs() < SNAP_EPSILON {
        rounded + 0.0
    } else {
        v
    }
}

/// The component→direction half of `FUN_004aade8`: `-atan2(vspeed, hspeed)`
/// in degrees, snapped to the nearest integer within `0.0001`, then
/// normalized by `direction -= floor(direction/360)*360` (`0x4aaf08`). The
/// normalize comes after the snap, so a heading 1e-5 short of a full turn
/// reads 0, not 360.
fn direction_from_components(hspeed: f64, vspeed: f64) -> f64 {
    let d = snap_to_integer((-vspeed).atan2(hspeed).to_degrees().rem_euclid(360.0));
    d - (d / 360.0).floor() * 360.0
}

#[derive(Debug, Clone)]
pub struct Instance {
    pub id: i32,
    /// Index into the object table.
    pub object: usize,
    pub x: f64,
    pub y: f64,
    /// The sprite this instance draws (`+0x04`), which starts as the object's
    /// own and is what the game rewrites for every facing and attack.
    pub sprite_index: i32,
    /// The position the instance had when the room started (`+0x60`/`+0x68`),
    /// which `action_move_start` returns to.
    pub xstart: f64,
    pub ystart: f64,
    /// The position before this frame's motion, for collision revert.
    pub xprevious: f64,
    pub yprevious: f64,
    /// Velocity components in pixels per step.
    pub hspeed: f64,
    pub vspeed: f64,
    /// The runner's stored `direction` (`+0x80`). The component refresh
    /// (`FUN_004aade8`) overwrites it from `hspeed`/`vspeed`, and its
    /// both-zero branch stores 0 (`0x4aae4f`). The direction and speed
    /// setters take a different path (`FUN_004aafe0`): they derive the
    /// components and leave this stored direction alone, so `speed = 0`
    /// keeps the heading while zeroing both components.
    pub last_direction: f64,
    pub gravity: f64,
    /// Degrees; 270 is downwards in GameMaker's y-down space.
    pub gravity_direction: f64,
    pub friction: f64,
    /// Animation state: current frame, advance per step, and scaling.
    pub image_index: f64,
    pub image_speed: f64,
    pub image_xscale: f64,
    pub image_yscale: f64,
    /// Image rotation in degrees (the runner's `image_angle`).
    pub angle: f64,
    /// Draw/collision ordering depth; lower draws first.
    pub depth: f64,
    /// Whether the instance is drawn. Invisible instances still run.
    pub visible: bool,
    /// Whether solid collisions apply to this instance.
    pub solid: bool,
    /// Whether the instance survives a room change.
    pub persistent: bool,
    /// Alarm countdowns in steps; -1 means unset.
    pub alarms: [i32; ALARM_COUNT],
    /// The runner's alive flag at +0x108; false means destroyed.
    pub alive: bool,
    /// The UI plane this instance belongs to, when it is a window and its
    /// children. Room instances are 0. A window opened later gets a higher
    /// plane, so its whole stack (background and its -12/-14 children) draws
    /// above an older window instead of weaving through it.
    pub ui_group: u32,
    /// User-defined variables (ids ≥ 10000 in the runner).
    pub vars: Vars,
}

impl Instance {
    /// A fresh instance with runner defaults (invisible `sprite_index`
    /// -1, alarms unset, user variables empty).
    pub fn new(id: i32, object: usize) -> Self {
        Instance {
            id,
            object,
            sprite_index: -1,
            x: 0.0,
            y: 0.0,
            xstart: 0.0,
            ystart: 0.0,
            // The runner initializes the previous-position fields to the
            // creation position, so a same-frame solid collision reverts to
            // where the instance actually is (never to an uninitialized 0,0).
            xprevious: 0.0,
            yprevious: 0.0,
            hspeed: 0.0,
            vspeed: 0.0,
            last_direction: 0.0,
            gravity: 0.0,
            gravity_direction: 270.0,
            friction: 0.0,
            image_index: 0.0,
            image_speed: 1.0,
            image_xscale: 1.0,
            image_yscale: 1.0,
            angle: 0.0,
            depth: 0.0,
            visible: true,
            solid: false,
            persistent: false,
            // -1 means "not armed", which is how the runner marks a free alarm.
            alarms: [-1; ALARM_COUNT],
            alive: true,
            ui_group: 0,
            vars: Vars::new(),
        }
    }

    /// `speed`: the magnitude of the horizontal and vertical speeds, with
    /// the runner's near-integer snap (`FUN_004aade8` stores 0 for a
    /// `1e-6` speed).
    pub fn speed(&self) -> f64 {
        snap_to_integer(self.hspeed.hypot(self.vspeed))
    }

    /// `direction`: degrees, in GameMaker's y-down space, read from the
    /// stored value (`FUN_00523998` reads `+0x80`). The stored value survives
    /// a zero `speed`, but the component refresh overwrites it, so a
    /// both-zero refresh reads 0 while a speed-setter stop keeps the heading.
    pub fn direction(&self) -> f64 {
        if self.hspeed == 0.0 && self.vspeed == 0.0 {
            self.last_direction
        } else {
            direction_from_components(self.hspeed, self.vspeed)
        }
    }

    /// Recompute the stored direction after a speed component changed.
    /// `FUN_004aade8` stores 0 when both components are zero (`0x4aae4f`);
    /// it does not keep the last heading. The direction and speed setters do
    /// not come through here: they call `FUN_004aafe0`, which leaves the
    /// stored direction untouched.
    pub(crate) fn refresh_direction(&mut self) {
        self.last_direction = if self.hspeed == 0.0 && self.vspeed == 0.0 {
            0.0
        } else {
            direction_from_components(self.hspeed, self.vspeed)
        };
    }

    /// Set velocity from a speed/heading pair (the `FUN_004aafe0` path:
    /// components update, the stored `direction` does not).
    pub fn set_speed_direction(&mut self, speed: f64, direction: f64) {
        let rad = direction.to_radians();
        // `FUN_004aafe0` derives the components from the stored speed and
        // direction, then snaps each to the nearest integer within `0.0001`:
        // direction 90 at speed 5 is exactly `hspeed = 0`, not `3e-16`.
        self.hspeed = snap_to_integer(speed * rad.cos());
        self.vspeed = snap_to_integer(-speed * rad.sin());
        self.last_direction = direction.rem_euclid(360.0);
    }

    fn real(name: &str, v: &Value) -> Option<f64> {
        match v {
            Value::Real(n) => Some(*n),
            Value::Str(_) => {
                // `name` only labels the numeric path's errors; a string
                // variable is simply absent here, never an error.
                let _ = name;
                None
            }
        }
    }

    /// Read a builtin variable by the name GML uses. `None` for names this
    /// instance does not carry (the caller then looks at user variables).
    pub fn get(&self, name: &str) -> Option<Value> {
        Some(Value::Real(match name {
            "sprite_index" => self.sprite_index as f64,
            "x" => self.x,
            "y" => self.y,
            "xprevious" => self.xprevious,
            "yprevious" => self.yprevious,
            "hspeed" => self.hspeed,
            "vspeed" => self.vspeed,
            "speed" => self.speed(),
            "direction" => self.direction(),
            "gravity" => self.gravity,
            "gravity_direction" => self.gravity_direction,
            "friction" => self.friction,
            "image_index" => self.image_index,
            "image_speed" => self.image_speed,
            "image_xscale" => self.image_xscale,
            "image_yscale" => self.image_yscale,
            "image_angle" | "angle" => self.angle,
            "depth" => self.depth,
            "id" => self.id as f64,
            "object_index" => self.object as f64,
            "visible" => bool_num(self.visible),
            "solid" => bool_num(self.solid),
            "persistent" => bool_num(self.persistent),
            _ => return None,
        }))
    }

    /// Write a builtin variable. Returns false when the name is not one.
    pub fn set(&mut self, name: &str, v: &Value) -> bool {
        let n = match Self::real(name, v) {
            Some(n) => n,
            None => return false,
        };
        let b = n >= 0.5;
        match name {
            "sprite_index" => self.sprite_index = n as i32,
            "x" => self.x = n,
            "y" => self.y = n,
            "xprevious" => self.xprevious = n,
            "yprevious" => self.yprevious = n,
            // FUN_004ab2dc/004ab310 are guarded writes: `fld [edx+0xa8];
            // fcomp [ebp+8]; je` (0x4ab2e1-0x4ab2ee) skips both the store and
            // the FUN_004aade8 refresh when the new value equals the stored
            // one. The refresh's both-zero branch stores direction 0, so an
            // unconditional refresh would reset a heading that a same-value
            // stop leaves alone in the runner.
            "hspeed" => {
                if self.hspeed != n {
                    self.hspeed = n;
                    self.refresh_direction();
                }
            }
            "vspeed" => {
                if self.vspeed != n {
                    self.vspeed = n;
                    self.refresh_direction();
                }
            }
            "speed" => {
                let d = self.direction();
                self.set_speed_direction(n, d);
            }
            "direction" => {
                let s = self.speed();
                self.set_speed_direction(s, n);
            }
            "gravity" => self.gravity = n,
            "gravity_direction" => self.gravity_direction = n,
            "friction" => self.friction = n,
            "image_index" => self.image_index = n,
            "image_speed" => self.image_speed = n,
            "image_xscale" => self.image_xscale = n,
            "image_yscale" => self.image_yscale = n,
            "image_angle" | "angle" => self.angle = n,
            "depth" => self.depth = n,
            "visible" => self.visible = b,
            "solid" => self.solid = b,
            "persistent" => self.persistent = b,
            _ => return false,
        }
        true
    }

    /// `alarm[0..11]`: out of range is the runner's own refusal.
    pub fn alarm(&self, i: usize) -> Option<i32> {
        self.alarms.get(i).copied()
    }

    /// Set alarm `i`; false when `i` is outside the runner's twelve.
    pub fn set_alarm(&mut self, i: usize, v: i32) -> bool {
        match self.alarms.get_mut(i) {
            Some(slot) => {
                *slot = v;
                true
            }
            None => false,
        }
    }
}

/// User-defined instance variables, ordered by name.
///
/// The runner keys these by numeric id (≥ 10000); the port keys them by the
/// name the script used. A sorted `Vec` keeps `BTreeMap`'s iteration order —
/// save files stay byte-identical — without a tree node allocation per
/// variable, and with one contiguous allocation per instance.
#[derive(Debug, Clone, Default)]
pub struct Vars {
    entries: Vec<(String, Value)>,
}

impl Vars {
    pub fn new() -> Self {
        Vars {
            entries: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    fn position(&self, name: &str) -> Result<usize, usize> {
        self.entries
            .binary_search_by(|(key, _)| key.as_str().cmp(name))
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.position(name).ok().map(|i| &self.entries[i].1)
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.position(name).is_ok()
    }

    pub fn insert(&mut self, name: String, value: Value) {
        match self.position(&name) {
            Ok(i) => self.entries[i].1 = value,
            Err(i) => self.entries.insert(i, (name, value)),
        }
    }

    /// Assign by borrowed name: an existing variable is overwritten in place,
    /// so a write to `hp` (every hit) allocates nothing. A new variable still
    /// owns its name, which is the only case that needs one (D23).
    pub fn set(&mut self, name: &str, value: Value) {
        match self.position(name) {
            Ok(i) => self.entries[i].1 = value,
            Err(i) => self.entries.insert(i, (name.to_string(), value)),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.entries.iter().map(|(key, value)| (key, value))
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.entries.iter().map(|(key, _)| key)
    }
}

fn bool_num(b: bool) -> f64 {
    if b {
        1.0
    } else {
        0.0
    }
}
