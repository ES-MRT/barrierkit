use super::*;

#[test]
fn a_face_turns_inside_out_in_the_dark() {
    let mask = |name, dark| {
        let (weight, scale) = (SymbolWeight::Regular, ImageScale::Medium);
        system_symbol(name, 20.0, weight, scale, false, dark, 2.0)
            .unwrap()
            .alpha
    };
    for (name, turns) in [
        ("face.smiling", true),
        ("face.smiling.inverse", true),
        ("star", false),
    ] {
        assert!((mask(name, false) != mask(name, true)) == turns, "{name}");
    }
}
