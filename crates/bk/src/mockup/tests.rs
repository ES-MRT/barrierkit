use freya_core::integration::Runner;
use freya_core::prelude::*;
use ragnarok::NodesState;
use torin::prelude::Size;

use super::*;

fn switch(on: bool) -> Rect {
    rect()
        .width(Size::px(26.0))
        .height(Size::px(15.0))
        .background(if on { Color::BLUE } else { Color::GRAY })
        .a11y_role(Role::Switch)
        .a11y_builder(move |node| node.set_toggled(on.into()))
        .child(
            rect()
                .width(Size::px(13.0))
                .height(Size::px(13.0))
                .background(Color::WHITE),
        )
}

fn drawn(view: fn() -> Element) -> Value {
    let mut runner = Runner::new(view);
    let mut tree = Tree::default();
    tree.apply_mutations(runner.sync_and_update(), 1.0);
    let mut font_collection = FontCollection::new();
    tree.measure_layout(
        Size2D::new(200.0, 100.0),
        &mut font_collection,
        &FontMgr::default(),
        &futures_channel::mpsc::unbounded().0,
        &mut NodesState::default(),
        1.0,
        &[],
    );
    let mut walk = Walk {
        tree: &tree,
        scale: 1.0,
        font_collection: &mut font_collection,
        svgs: Map::new(),
        images: Map::new(),
    };
    let mut layers = walk.node(NodeId::ROOT);
    nest(&mut layers, [0.0, 0.0], 1.0);
    layers.iter_mut().for_each(|layer| {
        stamp(layer);
    });
    document(&[Scene {
        id: 0,
        name: "Window".to_owned(),
        size: [200.0, 100.0],
        layers,
        svgs: walk.svgs,
        images: walk.images,
    }])
}

#[test]
fn switches_become_one_component_per_value_and_an_instance_per_use() {
    let mockup = drawn(|| {
        rect()
            .expanded()
            .child(switch(true))
            .child(switch(false))
            .child(switch(true))
            .into_element()
    });
    let names: Vec<&str> = mockup["components"]
        .as_array()
        .unwrap()
        .iter()
        .map(|component| component["n"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Toggle/Value=on, State=normal",
            "Toggle/Value=off, State=normal"
        ]
    );
    let uses = mockup["scenes"][0]["c"].as_array().unwrap();
    assert_eq!(uses.len(), 3);
    assert!(uses.iter().all(|layer| layer["k"] == "C"));
    assert_eq!(uses[0]["id"], uses[2]["id"]);
    assert_eq!(uses[1]["b"], json!([0.0, 15.0, 26.0, 15.0]));
}

#[test]
fn a_lone_switch_is_a_component_without_variants() {
    let mockup = drawn(|| rect().expanded().child(switch(true)).into_element());
    assert_eq!(mockup["components"][0]["n"], "Toggle");
}

#[test]
fn one_switch_in_two_sizes_is_a_variant_per_size() {
    let mockup = drawn(|| {
        rect()
            .expanded()
            .child(switch(true))
            .child(switch(true).width(Size::px(40.0)))
            .into_element()
    });
    assert_eq!(
        mockup["components"][1]["n"],
        "Toggle/Value=on, State=normal, Label=Window, Size=40x15"
    );
}

#[test]
fn base64_pads_what_does_not_fill_three_bytes() {
    assert_eq!(base64(b"Ma"), "TWE=");
    assert_eq!(base64(b"M"), "TQ==");
    assert_eq!(base64(b"Man"), "TWFu");
}
