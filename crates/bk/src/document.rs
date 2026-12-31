use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use freya_core::prelude::*;

use crate::controlled::use_latest;
use crate::file_dialog::FileDialog;
use crate::platform::{ObjectId, WindowControls, panels};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenedUrl {
    File(PathBuf),
    Other(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SaveChoice {
    Save,
    DontSave,
    Cancel,
}

type Writer = Rc<dyn Fn(&Path) -> io::Result<()>>;

#[derive(Clone)]
struct Registered {
    window: WindowControls,
    edited: State<bool>,
    closing: State<bool>,
}

thread_local! {
    // In the order their windows opened, the order Quit asks in.
    static DOCUMENTS: RefCell<Vec<Registered>> = const { RefCell::new(Vec::new()) };
    // What ends the app once every unsaved document has its answer.
    static QUIT: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static OPENED: Cell<Option<State<Vec<OpenedUrl>>>> = const { Cell::new(None) };
}

// The state is global so the platform can write it from outside the component tree, as it does for the window status.
fn opened() -> State<Vec<OpenedUrl>> {
    OPENED.with(|slot| {
        slot.get().unwrap_or_else(|| {
            let queue = State::create_global(Vec::new());
            slot.set(Some(queue));
            queue
        })
    })
}

/// Called by the platform when Finder, `open` or a link hands the app a file or an address.
pub(crate) fn deliver_open(url: OpenedUrl) {
    opened().write().push(url);
}

/// Called by the platform when the user closes a window; true when the document asks first and the window stays.
pub(crate) fn intercept_close(window: &ObjectId) -> bool {
    let Some(document) = unsaved(|document| document.window.id() == *window) else {
        return false;
    };
    let mut closing = document.closing;
    closing.set_if_modified(true);
    true
}

fn unsaved(wanted: impl Fn(&Registered) -> bool) -> Option<Registered> {
    DOCUMENTS.with_borrow(|all| {
        all.iter()
            .find(|document| *document.edited.peek() && wanted(document))
            .cloned()
    })
}

/// Asks about each unsaved document in turn, as `NSDocumentController` does on Quit, then runs `quit`; a Cancel
/// ends it. False when there is nothing to ask about, and the caller quits.
pub(crate) fn review_unsaved(quit: impl Fn() + 'static) -> bool {
    let asked = ask_next();
    if asked {
        QUIT.set(Some(Rc::new(quit)));
    }
    asked
}

fn ask_next() -> bool {
    let Some(document) = unsaved(|_| true) else {
        return false;
    };
    document.window.make_key_and_order_front();
    let mut closing = document.closing;
    closing.set_if_modified(true);
    true
}

fn answered(closes: bool) {
    let Some(quit) = QUIT.take().filter(|_| closes) else {
        return;
    };
    if ask_next() {
        QUIT.set(Some(quit));
    } else {
        quit();
    }
}

/// A window's document: the dirty flag, the file it lives in and how to write it.
#[derive(Clone)]
pub struct Document {
    edited: State<bool>,
    url: State<Option<PathBuf>>,
    window: WindowControls,
    writer: Rc<RefCell<Writer>>,
}

impl Document {
    /// An edited document shows the dot in the close button and asks "Save changes?" before its window closes.
    pub fn set_edited(&self, edited: bool) {
        let mut state = self.edited;
        state.set_if_modified(edited);
    }

    pub fn url(&self) -> Option<PathBuf> {
        self.url.read().clone()
    }

    pub fn set_url(&self, url: Option<PathBuf>) {
        let mut state = self.url;
        state.set_if_modified(url);
    }

    /// Writes the document to its file, asking for one first when it has none; true when it was written. An alert
    /// says why it was not, as `NSDocument` does.
    pub async fn save(&self) -> bool {
        let known = self.url.peek().clone();
        let path = match known {
            Some(path) => path,
            None => {
                let name = self.window.title.to_string();
                match FileDialog::save(name)
                    .present(&self.window)
                    .await
                    .into_iter()
                    .next()
                {
                    Some(path) => path,
                    None => return false,
                }
            }
        };
        let writer = self.writer.borrow().clone();
        if let Err(error) = writer(&path) {
            tracing::warn!(%error, path = %path.display(), "BarrierKit: the document was not written");
            panels::save_failed(&self.window, &path, &error).await;
            return false;
        }
        self.set_url(Some(path));
        self.set_edited(false);
        true
    }

    fn name(&self) -> String {
        self.url
            .peek()
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(
                || self.window.title.to_string(),
                |name| name.to_string_lossy().into_owned(),
            )
    }

    async fn confirm_close(&self) -> bool {
        match panels::confirm_save(&self.window, &self.name()).await {
            SaveChoice::Save => self.save().await,
            SaveChoice::DontSave => true,
            SaveChoice::Cancel => false,
        }
    }
}

/// `write` stores the document at a path; it runs for Save, so read the state it saves when it runs.
pub fn use_document(write: impl Fn(&Path) -> io::Result<()> + 'static) -> Document {
    let window = WindowControls::get();
    let edited = use_hook(|| State::create_global(false));
    let closing = use_hook(|| State::create_global(false));
    let url = use_hook(|| State::create_global(None::<PathBuf>));
    let slot = use_latest::<Writer>(Rc::new(write));
    let document = Document {
        edited,
        url,
        window: window.clone(),
        writer: slot,
    };

    let key = window.id();
    use_hook(|| {
        DOCUMENTS.with_borrow_mut(|all| {
            all.retain(|other| other.window.id() != key);
            all.push(Registered {
                window: window.clone(),
                edited,
                closing,
            });
        });
    });
    use_drop(move || {
        DOCUMENTS.with_borrow_mut(|all| all.retain(|document| document.window.id() != key));
        // Its question went with the window.
        if *closing.peek() {
            QUIT.take();
        }
    });

    let marked = window.clone();
    use_side_effect(move || {
        panels::mark_document(&marked, *edited.read(), url.read().as_deref());
    });

    let closer = document.clone();
    use_side_effect(move || {
        if !*closing.read() {
            return;
        }
        let document = closer.clone();
        let mut closing = closing;
        spawn(async move {
            let close = document.confirm_close().await;
            closing.set(false);
            if close {
                document.set_edited(false);
                document.window.close();
            }
            answered(close);
        });
    });
    document
}

pub(crate) fn use_open_url(on_open: Callback<OpenedUrl, ()>) {
    let latest = use_latest(on_open);
    let mut queue = opened();
    use_side_effect(move || {
        if queue.read().is_empty() {
            return;
        }
        let items = std::mem::take(&mut *queue.write());
        let on_open = latest.borrow().clone();
        for item in items {
            on_open.call(item);
        }
    });
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::WindowOptions;

    fn document(edited: bool) -> Registered {
        Registered {
            window: WindowControls::detached(&WindowOptions::new("", "")).0,
            edited: State::create_global(edited),
            closing: State::create_global(false),
        }
    }

    fn asked() -> Vec<bool> {
        DOCUMENTS.with_borrow(|all| all.iter().map(|one| *one.closing.peek()).collect())
    }

    fn answer(index: usize, closes: bool) {
        let mut document = DOCUMENTS.with_borrow(|all| all[index].clone());
        document.closing.set(false);
        document.edited.set(!closes);
        answered(closes);
    }

    #[test]
    fn quit_asks_about_each_unsaved_document_and_a_cancel_ends_it() {
        DOCUMENTS.set(vec![document(false), document(true), document(true)]);
        let quits = Rc::new(Cell::new(0));
        let quit = || {
            let quits = quits.clone();
            review_unsaved(move || quits.set(quits.get() + 1))
        };
        assert!(quit());
        assert_eq!(asked(), [false, true, false]);
        answer(1, true);
        assert_eq!(asked(), [false, false, true]);
        answer(2, false);
        // The quit ended with that Cancel: closing the last document only closes it.
        answer(2, true);
        assert_eq!(quits.get(), 0);

        DOCUMENTS.set(vec![document(true)]);
        assert!(quit());
        answer(0, true);
        assert_eq!(quits.get(), 1);
        assert!(!quit());
    }

    #[test]
    fn what_opens_before_any_window_waits_for_the_first() {
        thread_local!(static SEEN: RefCell<Vec<OpenedUrl>> = const { RefCell::new(Vec::new()) });
        deliver_open(OpenedUrl::File("/tmp/a".into()));
        let window = || {
            use_open_url(Callback::new(|url| {
                SEEN.with_borrow_mut(|seen| seen.push(url));
            }));
            rect()
        };
        let (mut window, ()) = TestingRunner::new(window, Size2D::new(10.0, 10.0), |_| {}, 1.0);
        window.sync_and_update();
        assert_eq!(SEEN.take(), [OpenedUrl::File("/tmp/a".into())]);
    }
}
