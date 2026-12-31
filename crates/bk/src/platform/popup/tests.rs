use super::*;

impl Popups {
    /// Popups whose queue a test reads: nothing opens them.
    pub(crate) fn for_tests() -> (Self, Rc<RefCell<Vec<PopupCommand>>>) {
        let (timers, _) = crate::platform::Timers::for_tests();
        let popups = Self {
            queue: Rc::default(),
            ping: timers.ping,
            next_id: Rc::default(),
            last_serial: Rc::default(),
            owner: ObjectId::null(),
            current: None,
            placed: Rc::default(),
            scroll_shift: Rc::default(),
            glass_luma: State::create_global(None),
        };
        let queue = popups.queue.clone();
        (popups, queue)
    }
}

#[test]
fn a_popup_margin_holds_its_whole_shadow() {
    // WINDOW_SHADOW_DARK.inactive: σ 7.75, 7 down, grown by WINDOW_SHADOW_SPREAD 0.5.
    assert_eq!(PopupFrame(PopupSurface::Menu).margin(), 31);
    // SHADOW_DARK's ambient layer: blur 56, 22 down.
    assert_eq!(PopupFrame(PopupSurface::Sheet).margin(), 106);
}

#[test]
fn a_second_menu_closes_the_first_and_a_submenu_closes_none() {
    let grabbed = Cell::new(None);
    let (first, second, submenu) = (PopupId(1), PopupId(2), PopupId(3));
    assert_eq!(superseded(&grabbed, first, true), None);
    // Two successive opens leave one menu: the second closes the first.
    assert_eq!(superseded(&grabbed, second, true), Some(first));
    assert_eq!(superseded(&grabbed, submenu, false), None);
    assert_eq!(grabbed.get(), Some(second));
}
