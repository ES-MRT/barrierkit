use std::sync::atomic::Ordering;

use bk::prelude::*;

const FOLDERS: [&str; 3] = ["/", "/usr", "/tmp"];

fn main() -> Result<(), RunError> {
    Application::new("com.example.folder-task")
        .window("Folder Task", || {
            let mut folder = use_state(|| FOLDERS[0]);
            let counted = use_task(*folder.read(), None, |folder| {
                let cancelled = task_cancelled();
                let entries = std::fs::read_dir(folder).ok()?;
                let listed = entries.take_while(|_| !cancelled.load(Ordering::Relaxed));
                Some((folder, listed.count()))
            });
            let shown = match *counted.read() {
                Some((done, count)) if done == *folder.read() => format!("{done}: {count} items"),
                _ => "Counting…".to_string(),
            };
            VStack::new()
                .child(Text::new(shown))
                .child(HStack::new().children(FOLDERS.map(|name| {
                    Button::new(name)
                        .on_press(move |_| folder.set(name))
                        .into_element()
                })))
        })
        .run()
}
