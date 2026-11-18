//! The instance and the variables the runner exposes on it.
//!
//! Field offsets are from `instance-fields.md`, derived from the accessors
//! GameMaker itself calls: x +0x50, y +0x58, xprevious +0x70, yprevious +0x78,
//! image_index +0x10, image_speed +0x18, alarms +0xd4 (twelve), destroyed +0x108.
//! The values live here as plain fields; accessor names map onto them.

use gmvm::value::Value;
use std::collections::BTreeMap;

/// The runner keeps twelve alarms.
pub const ALARM_COUNT: usize = 12;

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
    pub xprevious: f64,
    pub yprevious: f64,
    pub hspeed: f64,
    pub vspeed: f64,
    /// The last non-zero movement direction. GameMaker keeps `direction` as a
    /// variable: bringing `speed` to zero does not reset it, which is why a
    /// landing collision (`action_move_contact(direction, n)` followed by
    /// `vspeed = 0`) keeps moving along the direction it fell. Computing the
    /// direction from (0, 0) would answer 0 and slide the instance sideways.
    pub last_direction: f64,
    pub gravity: f64,
    /// Degrees; 270 is downwards in GameMaker's y-down space.
    pub gravity_direction: f64,
    pub friction: f64,
    pub image_index: f64,
    pub image_speed: f64,
    pub image_xscale: f64,
    pub image_yscale: f64,
    pub angle: f64,
    pub depth: f64,
    pub visible: bool,
    pub solid: bool,
    pub persistent: bool,
    pub alarms: [i32; ALARM_COUNT],
    /// The runner's alive flag at +0x108; false means destroyed.
    pub alive: bool,
    /// The UI plane this instance belongs to, when it is a window and its
    /// children. Room instances are 0. A window opened later gets a higher
    /// plane, so its whole stack (background and its -12/-14 children) draws
    /// above an older window instead of weaving through it.
    pub ui_group: u32,
    /// User-defined variables (ids ≥ 10000 in the runner).
    pub vars: BTreeMap<String, Value>,
}

impl Instance {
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
            vars: BTreeMap::new(),
        }
    }

    /// `speed`: the magnitude of the horizontal and vertical speeds.
    pub fn speed(&self) -> f64 {
        self.hspeed.hypot(self.vspeed)
    }

    /// `direction`: degrees, in GameMaker's y-down space. A stationary
    /// instance keeps the last direction it moved in; the runner stores
    /// `direction` separately and never zeroes it when `speed` reaches 0.
    pub fn direction(&self) -> f64 {
        if self.hspeed == 0.0 && self.vspeed == 0.0 {
            self.last_direction
        } else {
            (-self.vspeed).atan2(self.hspeed).to_degrees().rem_euclid(360.0)
        }
    }

    /// Recompute the stored direction after a speed component changed. A
    /// zero speed is not a direction, so it leaves `last_direction` alone.
    pub(crate) fn refresh_direction(&mut self) {
        if self.hspeed != 0.0 || self.vspeed != 0.0 {
            self.last_direction = (-self.vspeed).atan2(self.hspeed).to_degrees().rem_euclid(360.0);
        }
    }

    pub fn set_speed_direction(&mut self, speed: f64, direction: f64) {
        let rad = direction.to_radians();
        self.hspeed = speed * rad.cos();
        self.vspeed = -speed * rad.sin();
        self.last_direction = direction.rem_euclid(360.0);
    }

    fn real(name: &str, v: &Value) -> Option<f64> {
        match v {
            Value::Real(n) => Some(*n),
            Value::Str(_) => {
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
            "hspeed" => {
                self.hspeed = n;
                self.refresh_direction();
            }
            "vspeed" => {
                self.vspeed = n;
                self.refresh_direction();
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

fn bool_num(b: bool) -> f64 {
    if b {
        1.0
    } else {
        0.0
    }
}
