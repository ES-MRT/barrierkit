use super::*;
use std::fs;
use std::path::Path;

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

#[test]
fn index_defaults_and_size_rules_follow_the_spec() {
    let theme = parse_index(
        "[Icon Theme]\nName=T\nInherits=Parent, hicolor\nDirectories=16x16/places,scalable/places,48x48@2/places\n\n[16x16/places]\nSize=16\nType=Fixed\n\n[scalable/places]\nSize=64\nType=Scalable\nMinSize=8\nMaxSize=512\n\n[48x48@2/places]\nSize=48\nScale=2\n",
    );
    assert_eq!(theme.inherits, ["Parent", "hicolor"]);
    let [fixed, scalable, threshold] = &theme.dirs[..] else {
        panic!()
    };
    assert!(fixed.matches(16, 1) && !fixed.matches(17, 1));
    assert!(scalable.matches(500, 1) && !scalable.matches(500, 2));
    assert!(
        threshold.kind == Kind::Threshold && threshold.matches(50, 2) && !threshold.matches(51, 2)
    );
    assert_eq!(fixed.distance(32, 1), 16);
    assert_eq!(scalable.distance(4, 1), 4);
    assert_eq!(threshold.distance(20, 1), 72);
    let huge = parse_index(
        "[Icon Theme]\nDirectories=s\n[s]\nSize=64 \nScale=2\nType=Scalable\nMaxSize=4294967295\n",
    );
    assert!(huge.dirs[0].kind == Kind::Scalable && huge.dirs[0].size == 64);
    assert_eq!(huge.dirs[0].distance(16, 1), 112);
}

#[test]
fn find_walks_names_then_parents_then_hicolor_then_bare_dirs() {
    let root = std::env::temp_dir().join(format!("ctappearance-icon-theme-{}", std::process::id()));
    let (user, system) = (root.join("user"), root.join("system"));
    write(
        &user.join("Mine/index.theme"),
        "[Icon Theme]\nInherits=Base\nDirectories=32x32/places\n[32x32/places]\nSize=32\nType=Fixed\n",
    );
    write(&user.join("Mine/32x32/places/folder.png"), "mine");
    write(
        &system.join("Base/index.theme"),
        "[Icon Theme]\nDirectories=16x16/places,64x64/places\n[16x16/places]\nSize=16\nType=Fixed\n[64x64/places]\nSize=64\nType=Fixed\n",
    );
    write(&system.join("Base/16x16/places/folder-documents.svg"), "16");
    write(&system.join("Base/64x64/places/folder-documents.svg"), "64");
    write(
        &system.join("hicolor/index.theme"),
        "[Icon Theme]\nDirectories=48x48/apps\n[48x48/apps]\nSize=48\n",
    );
    write(&system.join("hicolor/48x48/apps/editor.png"), "editor");
    write(&system.join("loose.png"), "loose");
    let mut icons = Icons::new(vec![user.clone(), system.clone()]);
    let base = system.join("Base");
    assert_eq!(
        icons.find(&["folder-documents", "folder"], 32, 1, Some("Mine")),
        Some(user.join("Mine/32x32/places/folder.png"))
    );
    assert_eq!(
        icons.find(&["folder-documents"], 56, 1, Some("Mine")),
        Some(base.join("64x64/places/folder-documents.svg"))
    );
    assert_eq!(
        icons.find(&["folder-documents"], 20, 1, Some("Mine")),
        Some(base.join("16x16/places/folder-documents.svg"))
    );
    assert_eq!(
        icons.find(&["editor"], 128, 1, Some("Mine")),
        Some(system.join("hicolor/48x48/apps/editor.png"))
    );
    assert_eq!(
        icons.find(&["loose"], 16, 1, None),
        Some(system.join("loose.png"))
    );
    assert_eq!(
        icons.find(&["editor.png"], 48, 1, None),
        Some(system.join("hicolor/48x48/apps/editor.png"))
    );
    let loose = system.join("loose.png");
    assert_eq!(
        icons.find(&[loose.to_str().unwrap()], 16, 1, None),
        Some(loose.clone())
    );
    assert_eq!(icons.find(&["nothing"], 16, 1, Some("Mine")), None);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_miss_is_answered_again_until_the_themes_are_read_again() {
    let root = std::env::temp_dir().join(format!("ctappearance-icon-miss-{}", std::process::id()));
    write(
        &root.join("Mine/index.theme"),
        "[Icon Theme]\nDirectories=32x32/apps\n[32x32/apps]\nSize=32\n",
    );
    let mut icons = Icons::new(vec![root.clone()]);
    assert_eq!(icons.find(&["nothing"], 32, 1, Some("Mine")), None);
    // The miss stays answered even after the file appears; a fresh Icons walks again.
    write(&root.join("Mine/32x32/apps/nothing.png"), "now");
    assert_eq!(icons.find(&["nothing"], 32, 1, Some("Mine")), None);
    assert_eq!(
        Icons::new(vec![root.clone()]).find(&["nothing"], 32, 1, Some("Mine")),
        Some(root.join("Mine/32x32/apps/nothing.png"))
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hicolor_without_its_index_uses_the_standard_dirs() {
    let root = std::env::temp_dir().join(format!("ctappearance-hicolor-{}", std::process::id()));
    write(&root.join("hicolor/48x48/apps/foot.png"), "48");
    write(&root.join("hicolor/scalable/apps/foot.svg"), "svg");
    let mut icons = Icons::new(vec![root.clone()]);
    assert_eq!(
        icons.find(&["foot"], 48, 1, None),
        Some(root.join("hicolor/48x48/apps/foot.png"))
    );
    assert_eq!(
        icons.find(&["foot"], 128, 1, None),
        Some(root.join("hicolor/scalable/apps/foot.svg"))
    );
    fs::remove_dir_all(root).unwrap();
}
