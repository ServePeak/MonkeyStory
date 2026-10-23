use gmdata::fixtures::{executable, resolve};

#[test]
fn resolves_a_variable_that_points_at_a_file() {
    let dir = std::env::temp_dir().join("gmdata-fixtures");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("game.exe");
    std::fs::write(&file, b"MZ").unwrap();
    assert_eq!(resolve(Some(file.clone().into_os_string())), Some(file));
}

#[test]
fn rejects_an_absent_variable() {
    assert_eq!(resolve(None), None);
}

#[test]
fn rejects_a_path_that_is_not_a_file() {
    assert_eq!(resolve(Some("/nonexistent/game.exe".into())), None);
}

#[test]
fn the_real_executable_is_reachable_when_configured() {
    match executable() {
        Some(path) => assert!(path.is_file(), "{} should be a file", path.display()),
        None => eprintln!("skipped: MONKEYSTORY_EXE is not set"),
    }
}
