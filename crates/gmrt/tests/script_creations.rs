//! Which script, when run, creates the stat buttons (objects 56-63)?
//! Run each script through the port's VM via builtins::call and watch
//! the instance table grow.

use gmvm::value::Value;

#[test]
fn run_scripts_and_watch_creations() {
    let Some


(exe) = gmdata::fixtures::executable() else { return };
    let Ok((game, _stream)) = mkboot::load(&exe) 

else { return };
    let slot = *game.room_order.first().expect("room order") as usize;
    let room = game.rooms[slot].as_ref().expect("a room");
    let Ok(mut
 world) = mkboot::


world(&game, room) else { return };
    let _ = mkboot::game_start(&mut world);

    let names: Vec<String> = world
.scripts.keys().cloned().collect();
    for name in names {
        let before = world.instances.len();
        let res = 

gm
rt::builtins::call(&mut world, &name, &[]);
        let after = world.instances.len

        if after > before {
            println!(
                "script {:?} created {} instance(s), result {:?}",
                name,
                after 

before,
                res
            );
        }
    }
}
