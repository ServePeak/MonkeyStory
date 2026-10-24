#[test]
fn probe_string_params_that_look_like_expressions() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let mut hits: Vec<(String, String)> = Vec::new();
    for o in game.objects.iter().flatten() {
        for e in &o.events {
            for a in &e.actions {
                if a.f0c == 6 || a.f0c == 7 {
                    continue;
                }
                for (i, text) in a.str_params.iter().enumerate() {
                    let kind = a.int_params.get(i).copied().unwrap_or(0);
                    if matches!(kind, 1 | 2) && !text.trim().is_empty() {
                        let wrapped = format!("__p = ({})", text.trim());
                        if gmvm::parser::parse(&wrapped).is_ok() {
                            hits.push((a.name.clone(), text.clone()));
                        }
                    }
                }
            }
        }
    }
    println!("string parameters that also parse as expressions: {}", hits.len());
    for (name, text) in hits.iter().take(12) {
        println!("  {name}: {text:?}");
    }
}
