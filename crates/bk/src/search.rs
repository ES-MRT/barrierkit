//! Search by name, tag and kind: Haibara, Malaysia's search service (`org.malaysia.Haibara1`), on Linux and
//! Spotlight's `NSMetadataQuery` on macOS (docs/barrierkit/13-app.md#search).

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use freya_core::prelude::*;

use crate::lock;
use crate::platform::Timers;

pub use crate::platform::search::{MetadataQuery, available, folder_sizes, tags};
pub use ctappearance::query::{
    Comparison, Flags, Operator, ParseError, Predicate, Time, Value, escape,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Match {
    /// Every word of the text lies somewhere in the name.
    #[default]
    Contains,
    /// The name starts with the whole text.
    Prefix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
    Link,
    Other,
}

/// What a `MetadataQuery` finds: names that match `text` (case and accents ignored), of one of `kinds` (any when
/// empty), carrying `tag`, meeting `predicate`, under `scope` (everything indexed when `None`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub text: String,
    pub mode: Match,
    pub kinds: Vec<Kind>,
    pub tag: Option<String>,
    pub predicate: Option<Predicate>,
    pub scope: Option<PathBuf>,
}

impl Query {
    /// A query for Spotlight's syntax, `kMDItemFSName == "*x*"cd && kMDItemFSSize > 1000`, or where it breaks.
    pub fn parse(predicate: &str) -> Result<Self, ParseError> {
        Ok(Self {
            predicate: Some(ctappearance::query::parse(predicate)?),
            ..Self::default()
        })
    }
}

/// A found item; `modified` is known for files only.
#[derive(Clone, Debug, PartialEq)]
pub struct MetadataItem {
    pub path: PathBuf,
    pub kind: Kind,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    Added(Vec<MetadataItem>),
    Changed(Vec<MetadataItem>),
    Removed(Vec<PathBuf>),
    /// The first answer is complete; `complete` is false when the index does not yet cover the whole scope.
    Gathered {
        complete: bool,
    },
    /// The query ended: no service, a refused query or a scope that is gone.
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderSize {
    pub size: u64,
    pub disk_size: u64,
    pub items: u64,
}

type Callback = Box<dyn FnMut(Update) + Send>;

/// A query's callback, which stops for good once its `MetadataQuery` drops.
#[derive(Clone)]
pub(crate) struct Listener(Arc<Mutex<Option<Callback>>>);

impl Listener {
    pub(crate) fn new(on_update: impl FnMut(Update) + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Some(Box::new(on_update)))))
    }

    pub(crate) fn deliver(&self, update: Update) -> bool {
        lock(&self.0)
            .as_mut()
            .map(|on_update| on_update(update))
            .is_some()
    }

    // Taken under the lock: a callback under way ends before the drop returns, and none starts after it.
    pub(crate) fn close(&self) {
        lock(&self.0).take();
    }
}

fn apply(results: &mut Vec<MetadataItem>, update: Update) {
    match update {
        Update::Added(items) => results.extend(items),
        Update::Changed(items) => {
            for item in items {
                if let Some(kept) = results.iter_mut().find(|kept| kept.path == item.path) {
                    *kept = item;
                }
            }
        }
        Update::Removed(paths) => {
            let gone: HashSet<PathBuf> = paths.into_iter().collect();
            results.retain(|kept| !gone.contains(&kept.path));
        }
        Update::Gathered { .. } | Update::Failed(_) => {}
    }
}

#[derive(Default)]
struct Pending {
    restarted: bool,
    updates: Vec<Update>,
}

/// Hook that runs `query` while it stays the same and keeps its results, live, in a `State`; `None` runs nothing.
pub fn use_metadata_query(query: Option<Query>) -> State<Vec<MetadataItem>> {
    let results = use_state(Vec::new);
    let pending = use_hook(|| Arc::new(Mutex::new(Pending::default())));
    let wake = use_hook(|| {
        let pending = pending.clone();
        Rc::new(Timers::get().wakeup_until_dropped(move || {
            let Pending { restarted, updates } = std::mem::take(&mut *lock(&pending));
            let mut results = results;
            if restarted && !results.peek().is_empty() {
                results.write().clear();
            }
            if !updates.is_empty() {
                let mut found = results.write();
                for update in updates {
                    apply(&mut found, update);
                }
            }
        }))
    });
    let running = use_hook(|| Rc::new(RefCell::new((None::<Query>, None::<MetadataQuery>))));
    if running.borrow().0 != query {
        // The old query stops first, so its last results never land over the new ones.
        running.borrow_mut().1.take();
        *lock(&pending) = Pending {
            restarted: true,
            updates: Vec::new(),
        };
        wake.0.wake();
        let started = query.as_ref().map(|query| {
            let (pending, wake) = (pending.clone(), wake.0.clone());
            MetadataQuery::start(query, move |update| {
                if !matches!(update, Update::Gathered { .. } | Update::Failed(_)) {
                    lock(&pending).updates.push(update);
                    wake.wake();
                }
            })
        });
        *running.borrow_mut() = (query, started);
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, size: u64) -> MetadataItem {
        MetadataItem {
            path: PathBuf::from(path),
            kind: Kind::File,
            size,
            modified: None,
        }
    }

    #[test]
    fn updates_add_change_and_remove_results_by_path() {
        let mut results = Vec::new();
        apply(
            &mut results,
            Update::Added(vec![item("/a", 1), item("/b", 2)]),
        );
        apply(
            &mut results,
            Update::Changed(vec![item("/b", 5), item("/z", 9)]),
        );
        apply(&mut results, Update::Removed(vec![PathBuf::from("/a")]));
        apply(&mut results, Update::Gathered { complete: true });
        assert_eq!(results, [item("/b", 5)]);
    }

    #[test]
    fn a_closed_listener_never_calls_back_again() {
        let calls = Arc::new(Mutex::new(0));
        let counted = calls.clone();
        let listener = Listener::new(move |_| *lock(&counted) += 1);
        assert!(listener.deliver(Update::Gathered { complete: true }));
        listener.close();
        assert!(!listener.deliver(Update::Gathered { complete: true }));
        assert_eq!(*lock(&calls), 1);
    }
}
