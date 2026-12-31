use super::*;
use freya_testing::TestingRunner;

struct Counted(Rc<Cell<u32>>);

impl Drawing for Counted {
    fn draw(&mut self, _: &mut CanvasContext, _: f32) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn a_canvas_with_a_minimum_interval_waits_for_a_timer_that_only_a_draw_sets() {
    let draws = Rc::new(Cell::new(0));
    let every = Duration::from_millis(5);
    let (timers, queue) = Timers::for_tests();
    let counted = draws.clone();
    let (mut window, _) = TestingRunner::new(
        move || {
            let drawing = use_drawing(|| Counted(counted.clone()));
            AnimatedCanvas::new(drawing).minimum_interval(every)
        },
        torin::prelude::Size2D::new(20.0, 20.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    assert!(queue.borrow().is_empty());

    window.render();
    window.render();
    let (delay, step) = queue
        .borrow_mut()
        .pop()
        .expect("the timer of the next step");
    assert!(delay <= every && queue.borrow().is_empty());

    std::thread::sleep(every);
    window.run_in(|| step());
    window.sync_and_update();
    assert!(queue.borrow().is_empty());
    let before = draws.get();
    window.render();
    assert_eq!(draws.get(), before + 1);
    assert_eq!(queue.borrow().len(), 1);
}
