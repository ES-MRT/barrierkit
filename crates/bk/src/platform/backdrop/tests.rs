use super::*;

mod stacking {
    use freya_core::integration::Runner;
    use freya_core::prelude::*;
    use ragnarok::NodesState;

    use super::*;
    use crate::sheet::SHEET_TRAFFIC_LIGHTS;
    use crate::titlebar::TITLEBAR_OVERLAY_LAYER;

    fn laid_out(view: impl Fn() -> Element + 'static, window: Size2D, scale: f32) -> Tree {
        let mut runner = Runner::new(view);
        let mut tree = Tree::default();
        tree.apply_mutations(runner.sync_and_update(), scale);
        tree.measure_layout(
            window,
            &mut FontCollection::new(),
            &FontMgr::default(),
            &futures_channel::mpsc::unbounded().0,
            &mut NodesState::default(),
            f64::from(scale),
            &[],
        );
        tree
    }

    #[test]
    fn a_chrome_holds_the_focus_ring_around_its_glass() {
        let field = || {
            let field = rect()
                .margin(20.0)
                .width(Size::px(100.0))
                .height(Size::px(28.0))
                .child(Declared::glass(
                    14.0,
                    (100.0, 28.0),
                    (0.0, 0.0),
                    GlassLook::default(),
                ));
            let ringed = crate::interaction::ring(field, 14.0, Rgba::TRANSPARENT);
            rect().expanded().child(ringed).child(rect()).into_element()
        };
        let ring = ctdesign::FOCUS_RING.width;
        for scale in [1.0, 2.0] {
            let window = Size2D::new(300.0, 200.0) * scale;
            let chromes = collect(&laid_out(field, window, scale), window, scale);
            let expected = Placement {
                origin: ((20.0 - ring) as i32, (20.0 - ring) as i32),
                size: ((100.0 + 2.0 * ring) as u32, (28.0 + 2.0 * ring) as u32),
            };
            assert_eq!(chromes[0].placement(scale), expected);
            let glass = Requests::of(&chromes[0], scale).backdrop.rects;
            assert_eq!(glass, [(ring as i32, ring as i32, 100, 28)]);
        }
    }

    #[test]
    fn of_two_chromes_in_one_place_the_later_one_lies_above() {
        let chrome = |views: usize| {
            rect()
                .position(Position::new_absolute().top(0.0).left(0.0))
                .width(Size::fill())
                .height(Size::px(52.0))
                .layer(TITLEBAR_OVERLAY_LAYER)
                .child(Declared::filled_layer())
                .children((0..views).map(|_| rect().into_element()))
        };
        let tree = laid_out(
            move || {
                rect()
                    .expanded()
                    .child(rect().expanded())
                    .child(chrome(1))
                    .child(chrome(4))
                    .into_element()
            },
            Size2D::new(600.0, 400.0),
            1.0,
        );
        let sizes: Vec<usize> = collect(&tree, Size2D::new(600.0, 400.0), 1.0)
            .iter()
            .map(|chrome| chrome.nodes.len())
            .collect();
        assert_eq!(sizes, [3, 6]);
    }

    #[test]
    fn a_sheets_veil_covers_the_bar_and_leaves_the_windows_buttons_above_it() {
        let covering = || {
            rect()
                .position(Position::new_absolute().top(0.0).left(0.0))
                .width(Size::fill())
        };
        let view = move || {
            let buttons = rect()
                .width(Size::px(52.0))
                .height(Size::px(12.0))
                .layer(SHEET_TRAFFIC_LIGHTS)
                .child(Declared::lifted());
            let bar = covering()
                .height(Size::px(52.0))
                .layer(TITLEBAR_OVERLAY_LAYER)
                .child(Declared::soft_top_edge(52.0))
                .child(buttons);
            let veil = covering()
                .height(Size::fill())
                .layer(Layer::Overlay)
                .child(Declared::layer());
            rect().expanded().child(veil).child(bar).into_element()
        };
        let window = Size2D::new(600.0, 400.0);
        let chromes = collect(&laid_out(view, window, 1.0), window, 1.0);
        let sizes: Vec<_> = chromes
            .iter()
            .map(|chrome| chrome.placement(1.0).size)
            .collect();
        assert_eq!(sizes, [(600, 52), (600, 400), (52, 12)]);
        assert!(
            !chromes[0]
                .nodes
                .iter()
                .any(|node| chromes[2].nodes.contains(node))
        );
    }
}

mod requests {
    use super::*;

    #[test]
    fn a_chrome_with_two_top_edges_sends_the_deepest() {
        let edge = Effect::ScrollEdge {
            edge: Edge::Top,
            style: ScrollEdgeEffectStyle::Hard,
            fill: None,
        };
        let area = |y: f32, height: f32| Area::new((0.0, y).into(), (100.0, height).into());
        let chrome = Chrome {
            root: NodeId(std::num::NonZeroU64::new(1).unwrap()),
            nodes: Rc::from([]),
            area: area(0.0, 82.0),
            effects: vec![(edge, area(0.0, 52.0)), (edge, area(30.0, 52.0))],
        };
        let sent = Requests::of(&chrome, 1.0)
            .scroll_edge
            .map(|edge| edge.depth);
        assert_eq!(sent, Some(82));
    }
}
