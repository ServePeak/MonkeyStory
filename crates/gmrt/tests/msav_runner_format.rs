//! Runner-format (original exe) save compatibility.
//!
//! The port now writes its own clean v2 format, but `game_load` must read
//! three things: v2 files, legacy port files (pre-v2 writer incl. its
//! `LGSM`/`MSIN`/`MSVT` extensions), and genuine runner files as written
//! by `FUN_004e5b10` (layout: `decompile/notes/subsystem-io.md` §Saves,
//! writers `FUN_00525b44`/`FUN_004a8c44`/`FUN_004a8bc4` tagged values,
//! `FUN_004aea0c` room dump, `FUN_004ab990` instance records).
//!
//! The rich runner file below is built byte-by-byte from those writers:
//! one global (id 100042 = real 2.5, empty sublists), a 3-entry bool-flag
//! array [1,0,1], room count 1 with one occupied room carrying the
//! current room's fields, 8 backgrounds, 8 tiles, and one instance in
//! the first list with two user vars (real + empty string).

use gmrt::save::{from_bytes, read, Save};

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_bool(out: &mut Vec<u8>, b: bool) {
    put_u32(out, u32::from(b));
}
fn put_str(out: &mut Vec<u8>, s: &str) {
    put_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}
/// `FUN_004a8bc4`: kind dword, double, length-prefixed string.
fn put_value(out: &mut Vec<u8>, kind: u32, num: f64, text: &str) {
    put_u32(out, kind);
    put_f64(out, num);
    put_str(out, text);
}

/// One `FUN_004ab990` instance record: the full built-in dump followed by
/// the user-variable list (`FUN_004a8c44` shape: 0x1b8, count, records).
fn put_runner_instance(out: &mut Vec<u8>) {
    put_bool(out, true); // +0x04 byte
    put_i32(out, 12); // sprite_index +0x08
                      // image six: index, speed, xscale, yscale, angle, alpha
    for v in [0.5f64, 0.25, 1.0, 2.0, 90.0, 0.75] {
        put_f64(out, v);
    }
    put_i32(out, 0x4030_2010); // +0x40 (image_blend slot)
    put_i32(out, -1); // mask_index +0x44
                      // fourteen: depth, x, y, xstart, ystart, xprevious, yprevious,
                      // direction, speed, friction, gravity_direction, gravity, hspeed, vspeed
    for v in [
        -3.0f64, 111.0, 222.0, 100.0, 200.0, 110.0, 220.0, 270.0, 4.5, 0.1, 270.0, 0.3, 1.5, -2.5,
    ] {
        put_f64(out, v);
    }
    put_i32(out, 77); // +0xb8
    put_i32(out, 78); // +0xc0
    put_i32(out, 79); // +0xbc
    put_i32(out, 80); // +0xc4
    put_bool(out, false); // +0xc8 visible
    put_bool(out, true); // +0xc9 solid
    put_bool(out, false); // +0xca persistent
    put_i32(out, 99); // +0xcc
    for alarm in [3, -1, 30, -1, -1, -1, -1, -1, -1, -1, -1, -1] {
        put_i32(out, alarm);
    }
    put_bool(out, true); // +0x108
    put_bool(out, false); // +0x109
    put_i32(out, 5); // +0x10c
    for v in [0.0f64, 0.0, 1.0, 1.0, 0.0] {
        put_f64(out, v); // path five
    }
    put_i32(out, 0); // +0x138 path_endaction
    put_f64(out, 0.0); // +0x140
    put_f64(out, 0.0); // +0x148
    put_i32(out, -1); // +0x150 timeline_index
    put_f64(out, 0.0); // +0x158 timeline_position
    put_f64(out, 1.0); // +0x160 timeline_speed
    put_bool(out, false); // +0x168 timeline_running
    put_bool(out, true); // +0x169 timeline_loop
    put_str(out, ""); // +0x16c name
                      // user vars: 0x1b8, count 2, (id, value, sublists=0)x2
    put_u32(out, 0x1b8);
    put_u32(out, 2);
    put_u32(out, 10010);
    put_value(out, 0, 42.0, "");
    put_u32(out, 0);
    put_u32(out, 10011);
    put_value(out, 1, 0.0, "");
    put_u32(out, 0);
}

fn runner_save_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    // header (FUN_004e5b10 order/types)
    put_u32(&mut out, 0x21c);
    put_u32(&mut out, 0x64573); // game id
    put_i32(&mut out, 3); // room
    put_i32(&mut out, 1); // transition
    put_i32(&mut out, 314); // score dword
    put_i32(&mut out, 40); // lives dword
    put_f64(&mut out, 87.5); // health double
    put_i32(&mut out, 0); // uninterpreted
    put_u32(&mut out, 1048576); // frame dword
    put_bool(&mut out, true); // draw flag
                              // globals block (FUN_00525b44)
    put_u32(&mut out, 700);
    put_u32(&mut out, 0x1b8);
    put_u32(&mut out, 1); // one global
    put_u32(&mut out, 100042);
    put_value(&mut out, 0, 2.5, "");
    put_u32(&mut out, 0); // sublists
                          // bool-flag array
    put_u32(&mut out, 3);
    for b in [true, false, true] {
        put_bool(&mut out, b);
    }
    // rooms (FUN_004e5b10 row 12)
    put_u32(&mut out, 1);
    put_bool(&mut out, true); // occupied
                              // room dump (FUN_004aea0c)
    put_u32(&mut out, 0x21c);
    put_str(&mut out, "Monkey Cage");
    put_i32(&mut out, 640);
    put_i32(&mut out, 480);
    put_i32(&mut out, 0);
    put_bool(&mut out, false);
    put_i32(&mut out, 0xC0C0C0);
    put_bool(&mut out, false);
    put_str(&mut out, "");
    put_u32(&mut out, 8); // background count
    for i in 0..8 {
        put_bool(&mut out, i == 0);
        put_bool(&mut out, false);
        put_i32(&mut out, 100 + i as i32);
        put_f64(&mut out, f64::from(i));
        put_f64(&mut out, 2.0 * f64::from(i));
        put_bool(&mut out, false);
        put_bool(&mut out, true);
        put_f64(&mut out, 0.0);
        put_f64(&mut out, 0.0);
        put_f64(&mut out, 0.0);
        put_f64(&mut out, 0.0);
        put_i32(&mut out, 0);
        put_f64(&mut out, 0.0);
    }
    put_bool(&mut out, true); // tiles visible byte +0x40
    put_u32(&mut out, 8); // tile count
    for i in 0..8 {
        put_bool(&mut out, i < 3);
        put_i32(&mut out, 200 + i as i32);
        put_i32(&mut out, 0);
        put_i32(&mut out, 0);
        put_i32(&mut out, 0);
        put_i32(&mut out, 0);
        put_i32(&mut out, 0);
        put_i32(&mut out, 0);
        put_f64(&mut out, 0.0);
        put_i32(&mut out, 0);
        put_i32(&mut out, 0);
        put_i32(&mut out, 0);
        put_i32(&mut out, 0);
        put_i32(&mut out, i as i32); // last dword varies so a stride slip shows
    }
    // three instance lists
    put_u32(&mut out, 1);
    put_runner_instance(&mut out);
    put_u32(&mut out, 0);
    put_u32(&mut out, 0);
    // trailing dwords
    put_u32(&mut out, 777);
    put_u32(&mut out, 888);
    out
}

#[test]
fn runner_format_file_loads_with_state_intact() {
    let bytes = runner_save_bytes();
    let save = from_bytes(&bytes).expect("runner file parses");
    assert_eq!(save.game_id, 0x64573);
    assert_eq!(save.room, 3);
    assert_eq!(save.transition, 1);
    assert_eq!(save.score, 314.0);
    assert_eq!(save.lives, 40.0);
    assert_eq!(save.health, 87.5);
    assert_eq!(save.frame, 1048576);
    assert_eq!(save.bool_flags, vec![true, false, true], "flag array");
    assert_eq!(save.globals.len(), 1, "one numeric global");
    assert_eq!(save.globals[0].0, 100042);
    assert_eq!(save.globals[0].1, 2.5);
    assert_eq!(save.instances.len(), 1, "the one room instance");
    let (object, x, y, vars) = &save.instances[0];
    assert_eq!(*object, 12, "sprite slot doubles as first instance marker");
    assert_eq!(*x, 111.0);
    assert_eq!(*y, 222.0);
    assert_eq!(vars.len(), 2, "both user vars survive");
    assert_eq!(vars[0].0, "10010");
    assert_eq!(vars[0].1, 42.0);
    assert_eq!(vars[1].0, "10011");
    assert!(save.instance_state.len() == 1, "built-in dump carried");
    let st = &save.instance_state[0];
    assert_eq!(st.sprite_index, 12);
    assert_eq!(st.image_index, 0.5);
    assert_eq!(st.hspeed, 1.5);
    assert_eq!(st.vspeed, -2.5);
    assert_eq!(st.alarms[0], 3);
    assert_eq!(st.alarms[2], 30);
    assert_eq!(save.trailing, [777, 888]);
}

#[test]
fn twin_fixture_still_loads() {
    let twin = include_bytes!("fixtures/twin.msav");
    let save = from_bytes(twin).expect("twin fixture parses");
    assert_eq!(save.game_id, 0x539);
    assert_eq!(save.room, 7);
    assert_eq!(save.score, 12345.0);
    assert_eq!(save.frame, 1048576);
}

#[test]
fn legacy_port_file_still_loads() {
    // packaging/level40.sav was written by the pre-v2 port writer
    // (untagged globals, flat instances, LGSM/MSIN/MSVT extensions).
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/level40.sav");
    let save = read(&path)
        .expect("readable")
        .expect("legacy file parses as a save");
    assert_eq!(save.game_id, 0x64573);
    assert_eq!(save.score, 314.0);
    assert_eq!(save.lives, 40.0);
    assert!(!save.instances.is_empty(), "617-instance dump survives");
    assert_eq!(save.instances[0].0, 3);
    assert_eq!(save.instances[0].1, 640.0);
}
