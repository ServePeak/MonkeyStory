//! The runner's builtin table, extracted from the decompiled registration
//! calls (FUN_0052939c) and the char arrays their names live in.
//! Fields: name, minimum argument count, Pro-only flag.

/// One row of the runner's builtin table (see module docs).
pub struct Builtin {
    pub name: &'static str,
    pub min_args: u8,
    pub pro: bool,
}

pub static BUILTINS: &[Builtin] = &[
    Builtin {
        name: "MCI_command",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "abs",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_another_room",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_bounce",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_cd_pause",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "action_cd_play",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "action_cd_playing",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "action_cd_present",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "action_cd_resume",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "action_cd_stop",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "action_change_object",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_color",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_create_object",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_create_object_motion",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "action_create_object_random",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "action_current_room",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_draw_arrow",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "action_draw_background",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "action_draw_ellipse",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "action_draw_ellipse_gradient",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_draw_font",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_draw_font_old",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "action_draw_gradient_hor",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_draw_gradient_vert",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_draw_health",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "action_draw_life",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_draw_life_images",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_draw_line",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "action_draw_rectangle",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "action_draw_score",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_draw_sprite",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "action_draw_text",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_draw_text_transformed",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_draw_variable",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_effect",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_end_game",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_end_sound",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_execute_script",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "action_fill_color",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_font",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_fullscreen",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_highscore",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_highscore_clear",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_highscore_show",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "action_if",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_if_aligned",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_if_collision",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_if_dice",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_if_empty",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_if_health",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_if_life",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_if_mouse",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_if_next_room",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_if_number",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_if_object",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_if_previous_room",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_if_question",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_if_score",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_if_sound",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_if_variable",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_inherited",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_kill_object",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_kill_position",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_line_color",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_linear_step",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "action_load_game",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_message",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_move",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_move_contact",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_move_point",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_move_random",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_move_start",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_move_to",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_next_room",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_partemit_burst",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "action_partemit_create",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_partemit_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "action_partemit_stream",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "action_partsyst_clear",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "action_partsyst_create",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "action_partsyst_destroy",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "action_parttype_color",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_parttype_create",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_parttype_create_old",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_parttype_gravity",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "action_parttype_life",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "action_parttype_secondary",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "action_parttype_speed",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "action_path",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "action_path_end",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_path_old",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_path_position",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_path_speed",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_potential_step",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "action_previous_room",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_replace_background",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "action_replace_sound",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "action_replace_sprite",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "action_restart_game",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_reverse_xdir",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_reverse_ydir",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_save_game",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_set_alarm",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_set_caption",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "action_set_cursor",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "action_set_friction",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_set_gravity",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_set_health",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_set_hspeed",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_set_life",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_set_motion",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_set_score",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_set_sprite",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_set_timeline",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_set_timeline_position",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_set_timeline_speed",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_set_vspeed",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "action_show_info",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_show_video",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "action_sleep",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_snap",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_snapshot",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "action_sound",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "action_splash_image",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "action_splash_settings",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "action_splash_text",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "action_splash_video",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "action_splash_web",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "action_sprite_color",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "action_sprite_set",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "action_sprite_transform",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "action_timeline_pause",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_timeline_set",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "action_timeline_start",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_timeline_stop",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "action_webpage",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "action_wrap",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "arccos",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "arcsin",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "arctan",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "arctan2",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "background_add",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "background_add_background",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "background_assign",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "background_create_color",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "background_create_from_screen",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "background_create_from_surface",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "background_create_gradient",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "background_delete",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "background_duplicate",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "background_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "background_get_height",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "background_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "background_get_texture",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "background_get_width",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "background_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "background_replace",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "background_replace_background",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "background_save",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "background_set_alpha_from_background",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "cd_close_door",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_init",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_length",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_number",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_open_door",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_pause",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_paused",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_play",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "cd_playing",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_position",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_present",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_resume",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_set_position",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "cd_set_track_position",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "cd_stop",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_track",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "cd_track_length",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "cd_track_position",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "ceil",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "chr",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "clipboard_get_text",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "clipboard_has_text",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "clipboard_set_text",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "collision_circle",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "collision_ellipse",
        min_args: 7,
        pro: false,
    },
    Builtin {
        name: "collision_line",
        min_args: 7,
        pro: false,
    },
    Builtin {
        name: "collision_point",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "collision_rectangle",
        min_args: 7,
        pro: false,
    },
    Builtin {
        name: "color_get_blue",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "color_get_green",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "color_get_hue",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "color_get_red",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "color_get_saturation",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "color_get_value",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "cos",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "d3d_draw_block",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_draw_ellipsoid",
        min_args: 10,
        pro: true,
    },
    Builtin {
        name: "d3d_draw_floor",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_draw_wall",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_end",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_light_define_direction",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "d3d_light_define_point",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "d3d_light_enable",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "d3d_model_block",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_model_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_model_create",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_model_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_model_draw",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "d3d_model_ellipsoid",
        min_args: 10,
        pro: true,
    },
    Builtin {
        name: "d3d_model_floor",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_model_load",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "d3d_model_primitive_begin",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "d3d_model_primitive_end",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_model_save",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "d3d_model_vertex",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "d3d_model_vertex_color",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "d3d_model_vertex_normal",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "d3d_model_vertex_normal_color",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_model_vertex_normal_texture",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_model_vertex_texture",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "d3d_model_vertex_texture_color",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "d3d_model_wall",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_primitive_begin",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_primitive_begin_texture",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "d3d_primitive_end",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_set_culling",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_set_depth",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_set_fog",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "d3d_set_hidden",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_set_lighting",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_set_perspective",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_set_projection",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "d3d_set_projection_ortho",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "d3d_set_projection_perspective",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "d3d_set_shading",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_start",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_add_rotation_axis",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_add_rotation_x",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_add_rotation_y",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_add_rotation_z",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_add_scaling",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_add_translation",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_set_identity",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_set_rotation_axis",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_set_rotation_x",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_set_rotation_y",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_set_rotation_z",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_set_scaling",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_set_translation",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_stack_clear",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_stack_discard",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_stack_empty",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_stack_pop",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_stack_push",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_transform_stack_top",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "d3d_vertex",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "d3d_vertex_color",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "d3d_vertex_normal",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "d3d_vertex_normal_color",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "d3d_vertex_normal_texture",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "d3d_vertex_normal_texture_color",
        min_args: 10,
        pro: true,
    },
    Builtin {
        name: "d3d_vertex_texture",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "d3d_vertex_texture_color",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "date_compare_date",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_compare_datetime",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_compare_time",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_create_date",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "date_create_datetime",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "date_create_time",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "date_current_date",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "date_current_datetime",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "date_current_time",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "date_date_of",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_date_string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_datetime_string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_day_span",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_days_in_month",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_days_in_year",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_day",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_day_of_year",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_hour",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_hour_of_year",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_minute",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_minute_of_year",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_month",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_second",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_second_of_year",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_week",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_weekday",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_get_year",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_hour_span",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_inc_day",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_inc_hour",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_inc_minute",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_inc_month",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_inc_second",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_inc_week",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_inc_year",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_is_today",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_leap_year",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_minute_span",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_month_span",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_second_span",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_time_of",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_time_string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "date_valid_date",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "date_valid_datetime",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "date_valid_time",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "date_week_span",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "date_year_span",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "degtorad",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "directory_create",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "directory_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "discard_include_file",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "display_get_colordepth",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "display_get_frequency",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "display_get_height",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "display_get_width",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "display_mouse_get_x",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "display_mouse_get_y",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "display_mouse_set",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "display_reset",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "display_set_all",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "display_set_colordepth",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "display_set_frequency",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "display_set_size",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "display_test_all",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "distance_to_object",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "distance_to_point",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "draw_arrow",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "draw_background",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "draw_background_ext",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "draw_background_part",
        min_args: 7,
        pro: false,
    },
    Builtin {
        name: "draw_background_stretched",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "draw_background_stretched_ext",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "draw_background_tiled",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "draw_background_tiled_ext",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "draw_button",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "draw_circle",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "draw_circle_color",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "draw_clear",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "draw_clear_alpha",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "draw_ellipse",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "draw_ellipse_color",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "draw_get_alpha",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "draw_get_color",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "draw_getpixel",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "draw_highscore",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "draw_line",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "draw_line_color",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "draw_line_width",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "draw_line_width_color",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "draw_path",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "draw_point",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "draw_point_color",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "draw_primitive_begin",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "draw_primitive_begin_texture",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "draw_primitive_end",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "draw_rectangle",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "draw_rectangle_color",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "draw_roundrect",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "draw_roundrect_color",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "draw_set_alpha",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "draw_set_blend_mode",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "draw_set_blend_mode_ext",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "draw_set_circle_precision",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "draw_set_color",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "draw_set_font",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "draw_set_halign",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "draw_set_valign",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "draw_sprite",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "draw_sprite_ext",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "draw_sprite_part",
        min_args: 8,
        pro: false,
    },
    Builtin {
        name: "draw_sprite_stretched",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "draw_sprite_stretched_ext",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "draw_sprite_tiled",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "draw_sprite_tiled_ext",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "draw_surface",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "draw_surface_ext",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "draw_surface_part",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "draw_surface_stretched",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "draw_surface_stretched_ext",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "draw_surface_tiled",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "draw_surface_tiled_ext",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "draw_text",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "draw_text_color",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "draw_text_ext",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "draw_text_ext_color",
        min_args: 10,
        pro: true,
    },
    Builtin {
        name: "draw_text_ext_transformed",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "draw_text_transformed",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "draw_triangle",
        min_args: 7,
        pro: false,
    },
    Builtin {
        name: "draw_triangle_color",
        min_args: 10,
        pro: true,
    },
    Builtin {
        name: "draw_vertex",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "draw_vertex_color",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "draw_vertex_texture",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "draw_vertex_texture_color",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "ds_grid_add",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "ds_grid_add_disk",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_add_grid_region",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "ds_grid_add_region",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "ds_grid_clear",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_grid_copy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_grid_create",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_grid_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get_disk_max",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get_disk_mean",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get_disk_min",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get_disk_sum",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get_max",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get_mean",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get_min",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_get_sum",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_height",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_grid_multiply",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "ds_grid_multiply_disk",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_multiply_grid_region",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "ds_grid_multiply_region",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "ds_grid_read",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_grid_resize",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "ds_grid_set",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "ds_grid_set_disk",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_set_grid_region",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "ds_grid_set_region",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "ds_grid_shuffle",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_grid_value_disk_exists",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_value_disk_x",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_value_disk_y",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "ds_grid_value_exists",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "ds_grid_value_x",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "ds_grid_value_y",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "ds_grid_width",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_grid_write",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_list_add",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_list_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_list_copy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_list_create",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "ds_list_delete",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_list_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_list_empty",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_list_find_index",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_list_find_value",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_list_insert",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "ds_list_read",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_list_replace",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "ds_list_shuffle",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_list_size",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_list_sort",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_list_write",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_map_add",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "ds_map_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_map_copy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_map_create",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "ds_map_delete",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_map_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_map_empty",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_map_exists",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_map_find_first",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_map_find_last",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_map_find_next",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_map_find_previous",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_map_find_value",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_map_read",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_map_replace",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "ds_map_size",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_map_write",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_add",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "ds_priority_change_priority",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "ds_priority_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_copy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_priority_create",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "ds_priority_delete_max",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_delete_min",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_delete_value",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_priority_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_empty",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_find_max",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_find_min",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_find_priority",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_priority_read",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_priority_size",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_priority_write",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_queue_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_queue_copy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_queue_create",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "ds_queue_dequeue",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_queue_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_queue_empty",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_queue_enqueue",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_queue_head",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_queue_read",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_queue_size",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_queue_tail",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_queue_write",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_set_precision",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_stack_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_stack_copy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_stack_create",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "ds_stack_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_stack_empty",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_stack_pop",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_stack_push",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_stack_read",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ds_stack_size",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_stack_top",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "ds_stack_write",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "effect_clear",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "effect_create_above",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "effect_create_below",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "environment_get_variable",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "event_inherited",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "event_perform",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "event_perform_object",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "event_user",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "execute_program",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "execute_shell",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "exp",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "export_include_file",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "export_include_file_location",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "external_call0",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "external_call1",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "external_call2",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "external_call3",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "external_call4",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "external_call5",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "external_call6",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "external_call7",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "external_call8",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "external_define0",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "external_define1",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "external_define2",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "external_define3",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "external_define4",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "external_define5",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "external_define6",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "external_define7",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "external_define8",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "external_free",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "file_attributes",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_bin_close",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_bin_open",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_bin_position",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_bin_read_byte",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_bin_rewrite",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_bin_seek",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_bin_size",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_bin_write_byte",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_close",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "file_copy",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_delete",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_eof",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "file_eoln",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "file_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_find_close",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "file_find_first",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_find_next",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "file_open_append",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_open_read",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_open_write",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_read_real",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "file_read_string",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "file_readln",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "file_rename",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_text_close",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_eof",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_eoln",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_open_append",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_open_read",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_open_write",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_read_real",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_read_string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_readln",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_text_write_real",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_text_write_string",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "file_text_writeln",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_write_real",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_write_string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "file_writeln",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "filename_change_ext",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "filename_dir",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "filename_drive",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "filename_ext",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "filename_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "filename_path",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "floor",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_add",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "font_add_sprite",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "font_delete",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "font_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_get_bold",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_get_first",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_get_fontname",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_get_italic",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_get_last",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_get_size",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "font_replace",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "font_replace_sprite",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "frac",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "game_end",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "game_load",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "game_restart",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "game_save",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "get_color",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "get_directory",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "get_directory_alt",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "get_integer",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "get_open_filename",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "get_save_filename",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "get_string",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "highscore_add",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "highscore_add_current",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "highscore_clear",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "highscore_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "highscore_set_background",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "highscore_set_border",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "highscore_set_colors",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "highscore_set_font",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "highscore_set_strings",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "highscore_show",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "highscore_show_ext",
        min_args: 7,
        pro: false,
    },
    Builtin {
        name: "highscore_value",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "ini_close",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "ini_key_delete",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "ini_key_exists",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "ini_open",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "ini_read_real",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "ini_read_string",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "ini_section_delete",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "ini_section_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "ini_write_real",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "ini_write_string",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "instance_activate_all",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "instance_activate_object",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "instance_activate_region",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "instance_change",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "instance_copy",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "instance_create",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "instance_deactivate_all",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "instance_deactivate_object",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "instance_deactivate_region",
        min_args: 6,
        pro: false,
    },
    Builtin {
        name: "instance_destroy",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "instance_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "instance_find",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "instance_furthest",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "instance_nearest",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "instance_number",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "instance_place",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "instance_position",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "instance_sprite",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "io_clear",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "io_handle",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "irandom",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "irandom_range",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "is_real",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "is_string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_axes",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_buttons",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_check_button",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "joystick_direction",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_has_pov",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_pov",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_rpos",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_upos",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_vpos",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_xpos",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_ypos",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "joystick_zpos",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_check",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_check_direct",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_check_pressed",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_check_released",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_clear",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_get_map",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_get_numlock",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "keyboard_key_press",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_key_release",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_set_map",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "keyboard_set_numlock",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "keyboard_unset_map",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "keyboard_wait",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "lengthdir_x",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "lengthdir_y",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "ln",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "load_info",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "log10",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "log2",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "logn",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "make_color",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "make_color_hsv",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "make_color_rgb",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "max3",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "merge_color",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "message_alpha",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "message_background",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "message_button",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "message_button_font",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "message_caption",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "message_input_color",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "message_input_font",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "message_mouse_color",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "message_position",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "message_size",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "message_text_font",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "min3",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "motion_add",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "motion_set",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "mouse_check_button",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "mouse_check_button_pressed",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "mouse_check_button_released",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "mouse_clear",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "mouse_wait",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "mouse_wheel_down",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "mouse_wheel_up",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "move_bounce",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "move_bounce_all",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "move_bounce_solid",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "move_contact",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "move_contact_all",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "move_contact_solid",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "move_outside_all",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "move_outside_solid",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "move_random",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "move_snap",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "move_towards_point",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "move_wrap",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "mp_grid_add_cell",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "mp_grid_add_instances",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "mp_grid_add_rectangle",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "mp_grid_clear_all",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mp_grid_clear_cell",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "mp_grid_clear_rectangle",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "mp_grid_create",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "mp_grid_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mp_grid_draw",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mp_grid_path",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "mp_linear_path",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "mp_linear_path_object",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "mp_linear_step",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "mp_linear_step_object",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "mp_potential_path",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "mp_potential_path_object",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "mp_potential_settings",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "mp_potential_step",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "mp_potential_step_object",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "mplay_connect_status",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_data_mode",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_data_read",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_data_write",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "mplay_end",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_init_ipx",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_init_modem",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "mplay_init_serial",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "mplay_init_tcpip",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_ipaddress",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_message_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_message_count",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_message_id",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_message_name",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_message_player",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_message_receive",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_message_send",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "mplay_message_send_guaranteed",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "mplay_message_value",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_player_find",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_player_id",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_player_name",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_session_create",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "mplay_session_end",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_session_find",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "mplay_session_join",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "mplay_session_mode",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_session_name",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "mplay_session_status",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "object_add",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "object_delete",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "object_event_add",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "object_event_clear",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "object_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_get_depth",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_get_mask",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_get_parent",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_get_persistent",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_get_solid",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_get_sprite",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_get_visible",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_is_ancestor",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "object_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "object_set_depth",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "object_set_mask",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "object_set_parent",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "object_set_persistent",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "object_set_solid",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "object_set_sprite",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "object_set_visible",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "ord",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "parameter_count",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "parameter_string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "part_attractor_clear",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_attractor_create",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_attractor_destroy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_attractor_destroy_all",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_attractor_exists",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_attractor_force",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "part_attractor_position",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "part_changer_clear",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_changer_create",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_changer_destroy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_changer_destroy_all",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_changer_exists",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_changer_kind",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_changer_region",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "part_changer_types",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "part_deflector_clear",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_deflector_create",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_deflector_destroy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_deflector_destroy_all",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_deflector_exists",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_deflector_friction",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_deflector_kind",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_deflector_region",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "part_destroyer_clear",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_destroyer_create",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_destroyer_destroy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_destroyer_destroy_all",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_destroyer_exists",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_destroyer_region",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "part_emitter_burst",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "part_emitter_clear",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_emitter_create",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_emitter_destroy",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_emitter_destroy_all",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_emitter_exists",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_emitter_region",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "part_emitter_stream",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "part_particles_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_particles_count",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_particles_create",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "part_particles_create_color",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "part_system_automatic_draw",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_system_automatic_update",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_system_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_system_create",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "part_system_depth",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_system_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_system_draw_order",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_system_drawit",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_system_exists",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_system_position",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_system_update",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_type_alpha",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "part_type_alpha1",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_type_alpha2",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_type_alpha3",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "part_type_blend",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_type_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_type_color",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "part_type_color1",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_type_color2",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_type_color3",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "part_type_color_hsv",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "part_type_color_mix",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_type_color_rgb",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "part_type_create",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "part_type_death",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_type_destroy",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_type_direction",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "part_type_exists",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "part_type_gravity",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_type_life",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_type_orientation",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "part_type_scale",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "part_type_shape",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "part_type_size",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "part_type_speed",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "part_type_sprite",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "part_type_step",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "path_add",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "path_add_point",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "path_append",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "path_assign",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "path_change_point",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "path_clear_points",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "path_delete",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "path_delete_point",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "path_duplicate",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "path_end",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "path_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "path_flip",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "path_get_closed",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "path_get_kind",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "path_get_length",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "path_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "path_get_number",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "path_get_point_speed",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "path_get_point_x",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "path_get_point_y",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "path_get_precision",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "path_get_speed",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "path_get_x",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "path_get_y",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "path_insert_point",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "path_mirror",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "path_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "path_reverse",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "path_rotate",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "path_scale",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "path_set_closed",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "path_set_kind",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "path_set_precision",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "path_shift",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "path_start",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "place_empty",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "place_free",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "place_meeting",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "place_snapped",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "point_direction",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "point_distance",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "position_change",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "position_destroy",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "position_empty",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "position_meeting",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "power",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "radtodeg",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "random",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "random_get_seed",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "random_range",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "random_set_seed",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "randomize",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "real",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "registry_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "registry_exists_ext",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "registry_read_real",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "registry_read_real_ext",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "registry_read_string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "registry_read_string_ext",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "registry_set_root",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "registry_write_real",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "registry_write_real_ext",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "registry_write_string",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "registry_write_string_ext",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "room_add",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "room_assign",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "room_duplicate",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "room_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "room_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "room_goto",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "room_goto_next",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "room_goto_previous",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "room_instance_add",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "room_instance_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "room_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "room_next",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "room_previous",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "room_restart",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "room_set_background_color",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "room_set_caption",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "room_set_code",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "room_set_height",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "room_set_persistent",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "room_set_view_enabled",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "room_set_width",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "room_tile_add",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "room_tile_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "round",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "screen_redraw",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "screen_refresh",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "screen_save",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "screen_save_part",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "screen_wait_vsync",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "script_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "script_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "script_get_text",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "script_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "set_application_title",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "set_automatic_draw",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "set_program_priority",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "set_synchronization",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "show_debug_message",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "show_error",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "show_image",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "show_info",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "show_menu",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "show_menu_pos",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "show_message",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "show_message_ext",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "show_question",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "show_text",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "show_video",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "sign",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sin",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sleep",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_3d_set_sound_cone",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "sound_3d_set_sound_distance",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "sound_3d_set_sound_position",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "sound_3d_set_sound_velocity",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "sound_add",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "sound_background_tempo",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_delete",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "sound_discard",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_effect_chorus",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "sound_effect_compressor",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "sound_effect_echo",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "sound_effect_equalizer",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "sound_effect_flanger",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "sound_effect_gargle",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "sound_effect_reverb",
        min_args: 5,
        pro: true,
    },
    Builtin {
        name: "sound_effect_set",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "sound_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_fade",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "sound_get_kind",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_get_preload",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_global_volume",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_isplaying",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_loop",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_pan",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "sound_play",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_replace",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "sound_restore",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_set_search_directory",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_stop",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sound_stop_all",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "sound_volume",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "splash_set_adapt",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_border",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_caption",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_close_button",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_color",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_cursor",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_fullscreen",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_interrupt",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_main",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_position",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "splash_set_scale",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_size",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "splash_set_stop_key",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_stop_mouse",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_set_top",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "splash_show_image",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "splash_show_text",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "splash_show_video",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "splash_show_web",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "sprite_add",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "sprite_add_from_screen",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "sprite_add_from_surface",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "sprite_add_sprite",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "sprite_assign",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "sprite_collision_mask",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "sprite_create_from_screen",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "sprite_create_from_surface",
        min_args: 9,
        pro: true,
    },
    Builtin {
        name: "sprite_delete",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "sprite_duplicate",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "sprite_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_bbox_bottom",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_bbox_left",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_bbox_right",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_bbox_top",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_height",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_number",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_texture",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "sprite_get_width",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_xoffset",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_get_yoffset",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_merge",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "sprite_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sprite_replace",
        min_args: 7,
        pro: true,
    },
    Builtin {
        name: "sprite_replace_sprite",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "sprite_save",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "sprite_save_strip",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "sprite_set_alpha_from_sprite",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "sprite_set_offset",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "sqr",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "sqrt",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_char_at",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "string_copy",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "string_count",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "string_delete",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "string_digits",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_format",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "string_height",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_height_ext",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "string_insert",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "string_length",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_letters",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_lettersdigits",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_lower",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_pos",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "string_repeat",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "string_replace",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "string_replace_all",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "string_upper",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_width",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "string_width_ext",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "surface_copy",
        min_args: 4,
        pro: true,
    },
    Builtin {
        name: "surface_copy_part",
        min_args: 8,
        pro: true,
    },
    Builtin {
        name: "surface_create",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "surface_exists",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "surface_free",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "surface_get_height",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "surface_get_texture",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "surface_get_width",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "surface_getpixel",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "surface_reset_target",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "surface_save",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "surface_save_part",
        min_args: 6,
        pro: true,
    },
    Builtin {
        name: "surface_set_target",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "tan",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "texture_exists",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "texture_get_height",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "texture_get_width",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "texture_preload",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "texture_set_blending",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "texture_set_interpolation",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "texture_set_priority",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "texture_set_repeat",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "tile_add",
        min_args: 8,
        pro: false,
    },
    Builtin {
        name: "tile_delete",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_delete_at",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "tile_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_find",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "tile_get_alpha",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_background",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_blend",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_depth",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_height",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_left",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_top",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_visible",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_width",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_x",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_xscale",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_y",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_get_yscale",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_layer_delete",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_layer_delete_at",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "tile_layer_depth",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "tile_layer_find",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "tile_layer_hide",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_layer_shift",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "tile_layer_show",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "tile_set_alpha",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "tile_set_background",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "tile_set_blend",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "tile_set_depth",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "tile_set_position",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "tile_set_region",
        min_args: 5,
        pro: false,
    },
    Builtin {
        name: "tile_set_scale",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "tile_set_visible",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "timeline_add",
        min_args: 0,
        pro: true,
    },
    Builtin {
        name: "timeline_clear",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "timeline_delete",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "timeline_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "timeline_get_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "timeline_moment_add",
        min_args: 3,
        pro: true,
    },
    Builtin {
        name: "timeline_moment_clear",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "timeline_name",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "transition_define",
        min_args: 2,
        pro: true,
    },
    Builtin {
        name: "transition_exists",
        min_args: 1,
        pro: true,
    },
    Builtin {
        name: "variable_global_array2_get",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "variable_global_array2_set",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "variable_global_array_get",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "variable_global_array_set",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "variable_global_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "variable_global_get",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "variable_global_set",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "variable_local_array2_get",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "variable_local_array2_set",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "variable_local_array_get",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "variable_local_array_set",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "variable_local_exists",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "variable_local_get",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "variable_local_set",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "window_center",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_default",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_caption",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_color",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_cursor",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_fullscreen",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_height",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_region_height",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_region_scale",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_region_width",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_showborder",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_showicons",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_sizeable",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_stayontop",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_visible",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_width",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_x",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_get_y",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_handle",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_mouse_get_x",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_mouse_get_y",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_mouse_set",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "window_set_caption",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_set_color",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_set_cursor",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_set_fullscreen",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_set_position",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "window_set_rectangle",
        min_args: 4,
        pro: false,
    },
    Builtin {
        name: "window_set_region_scale",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "window_set_region_size",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "window_set_showborder",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_set_showicons",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_set_size",
        min_args: 2,
        pro: false,
    },
    Builtin {
        name: "window_set_sizeable",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_set_stayontop",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_set_visible",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_view_mouse_get_x",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_view_mouse_get_y",
        min_args: 1,
        pro: false,
    },
    Builtin {
        name: "window_view_mouse_set",
        min_args: 3,
        pro: false,
    },
    Builtin {
        name: "window_views_mouse_get_x",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_views_mouse_get_y",
        min_args: 0,
        pro: false,
    },
    Builtin {
        name: "window_views_mouse_set",
        min_args: 2,
        pro: false,
    },
];

/// Look a builtin up by name (the table is sorted).
pub fn lookup(name: &str) -> Option<&'static Builtin> {
    BUILTINS
        .binary_search_by(|b| b.name.cmp(name))
        .ok()
        .map(|i| &BUILTINS[i])
}

/// Refuse a call the runner would refuse: unknown name, too few arguments, or a
/// Pro builtin without Pro.
pub fn check_call(name: &str, argc: usize, pro: bool) -> Result<(), crate::error::Error> {
    let b = lookup(name).ok_or(crate::error::Error::Message("unknown function"))?;
    if argc < b.min_args as usize {
        return Err(crate::error::Error::Message("wrong number of arguments"));
    }
    if b.pro && !pro {
        return Err(crate::error::Error::Message(
            "This function is only available in the Pro Edition.",
        ));
    }
    Ok(())
}
