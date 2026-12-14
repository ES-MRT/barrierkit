use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::{Arc, mpsc};
use std::time::{Duration, UNIX_EPOCH};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_foundation::{
    NSArray, NSCompoundPredicate, NSCopying, NSDate, NSMetadataItem,
    NSMetadataItemContentTypeTreeKey, NSMetadataItemFSContentChangeDateKey,
    NSMetadataItemFSSizeKey, NSMetadataItemPathKey, NSMetadataQuery,
    NSMetadataQueryDidFinishGatheringNotification, NSMetadataQueryDidUpdateNotification,
    NSMetadataQueryLocalComputerScope, NSMetadataQueryUpdateAddedItemsKey,
    NSMetadataQueryUpdateChangedItemsKey, NSMetadataQueryUpdateRemovedItemsKey, NSNotification,
    NSNotificationCenter, NSNumber, NSOperationQueue, NSPredicate, NSString, NSURL,
};

use crate::search::{FolderSize, Kind, Listener, Match, MetadataItem, Query, Update};

const TAGS: &str = "kMDItemUserTags";
const FOLDER: &str = "public.folder";
// Spotlight answers from its index; a caller falls back rather than wait on a busy `mds`.
const TIMEOUT: Duration = Duration::from_secs(2);

enum Event<'a> {
    Gathered(&'a NSMetadataQuery),
    Updated(&'a NSNotification),
    Refused,
}

/// An `NSMetadataQuery` on an operation queue of its own, so it needs no run loop; dropping it stops it.
struct Running {
    query: Retained<NSMetadataQuery>,
    queue: Retained<NSOperationQueue>,
    observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let center = NSNotificationCenter::defaultCenter();
        for observer in &self.observers {
            // SAFETY: each observer is a token `addObserverForName:object:queue:usingBlock:` returned.
            unsafe { center.removeObserver(AsRef::<AnyObject>::as_ref(&**observer)) };
        }
        let query = self.query.clone();
        // SAFETY: the block owns its query; the query's own queue runs it, as it runs the query.
        unsafe {
            self.queue
                .addOperationWithBlock(&RcBlock::new(move || query.stopQuery()))
        };
    }
}

fn run(
    predicate: &NSPredicate,
    scope: Option<&Path>,
    on_event: impl Fn(Event) + Send + Sync + 'static,
) -> Running {
    let query = NSMetadataQuery::new();
    query.setPredicate(Some(predicate));
    let scope: Retained<AnyObject> = match scope {
        Some(scope) => NSURL::fileURLWithPath(&NSString::from_str(&scope.to_string_lossy())).into(),
        // SAFETY: a constant string Foundation exports.
        None => unsafe { NSMetadataQueryLocalComputerScope }.copy().into(),
    };
    // SAFETY: a search scope is a file URL or one of the scope constants.
    unsafe { query.setSearchScopes(&NSArray::from_retained_slice(&[scope])) };
    let queue = NSOperationQueue::new();
    queue.setMaxConcurrentOperationCount(1);
    // SAFETY: the query keeps its queue; both live in `Running`.
    unsafe { query.setOperationQueue(Some(&queue)) };
    let on_event = Arc::new(on_event);
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: constant notification names Foundation exports.
    let names = unsafe {
        [
            NSMetadataQueryDidFinishGatheringNotification,
            NSMetadataQueryDidUpdateNotification,
        ]
    };
    let heard = on_event.clone();
    let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
        // SAFETY: Foundation passes a live notification for the block's call, and the name is its constant.
        let (notification, updated) =
            unsafe { (notification.as_ref(), NSMetadataQueryDidUpdateNotification) };
        if notification.name().isEqualToString(updated) {
            heard(Event::Updated(notification));
        } else if let Some(query) = notification
            .object()
            .and_then(|object| object.downcast::<NSMetadataQuery>().ok())
        {
            heard(Event::Gathered(&query));
        }
    });
    let observers = names
        .into_iter()
        .map(|name| {
            // SAFETY: the object is the query and the queue its own; `Running` removes the observer before both go.
            unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    Some(&query),
                    Some(&queue),
                    &block,
                )
            }
        })
        .collect();
    let started = query.clone();
    // SAFETY: the block owns its query; NSMetadataQuery starts on the queue it posts to.
    unsafe {
        queue.addOperationWithBlock(&RcBlock::new(move || {
            if !started.startQuery() {
                on_event(Event::Refused);
            }
        }))
    };
    Running {
        query,
        queue,
        observers,
    }
}

fn predicate(format: &str, value: &str) -> Retained<NSPredicate> {
    let value: Retained<AnyObject> = NSString::from_str(value).into();
    // SAFETY: the format has one `%@` and the array one string, so the value is never read as syntax.
    unsafe {
        NSPredicate::predicateWithFormat_argumentArray(
            &NSString::from_str(format),
            Some(&NSArray::from_retained_slice(&[value])),
        )
    }
}

// NSMetadataQuery throws on a compound predicate of fewer than two parts.
fn all(mut parts: Vec<Retained<NSPredicate>>) -> Retained<NSPredicate> {
    match parts.len() {
        0 => predicate("kMDItemFSName LIKE %@", "*"),
        1 => parts.remove(0),
        _ => Retained::into_super(NSCompoundPredicate::andPredicateWithSubpredicates(
            &NSArray::from_retained_slice(&parts),
        )),
    }
}

fn any(mut parts: Vec<Retained<NSPredicate>>) -> Retained<NSPredicate> {
    match parts.len() {
        0 => predicate("kMDItemFSName == %@", ""),
        1 => parts.remove(0),
        _ => Retained::into_super(NSCompoundPredicate::orPredicateWithSubpredicates(
            &NSArray::from_retained_slice(&parts),
        )),
    }
}

// Spotlight indexes no links, and every other item is a file or a folder; none when Spotlight cannot read the predicate.
fn query_predicate(query: &Query) -> Option<Retained<NSPredicate>> {
    let words: Vec<Retained<NSPredicate>> = match query.mode {
        Match::Contains => query
            .text
            .split_whitespace()
            .map(|word| predicate("kMDItemFSName CONTAINS[cd] %@", word))
            .collect(),
        Match::Prefix => vec![predicate("kMDItemFSName BEGINSWITH[cd] %@", &query.text)],
    };
    let tag = query
        .tag
        .iter()
        .map(|tag| predicate(&format!("{TAGS} ==[c] %@"), tag));
    let folder = || predicate("kMDItemContentTypeTree == %@", FOLDER);
    let kinds = (!query.kinds.is_empty()).then(|| {
        let kinds: Vec<Retained<NSPredicate>> = query
            .kinds
            .iter()
            .filter_map(|kind| match kind {
                Kind::Folder => Some(folder()),
                Kind::File => Some(Retained::into_super(
                    NSCompoundPredicate::notPredicateWithSubpredicate(&folder()),
                )),
                Kind::Link | Kind::Other => None,
            })
            .collect();
        any(kinds)
    });
    let raw = match &query.predicate {
        Some(raw) => Some(NSPredicate::predicateFromMetadataQueryString(
            &NSString::from_str(&raw.to_string()),
        )?),
        None => None,
    };
    Some(all(words
        .into_iter()
        .chain(tag)
        .chain(kinds)
        .chain(raw)
        .collect()))
}

fn value(item: &NSMetadataItem, key: &NSString) -> Option<Retained<AnyObject>> {
    item.valueForAttribute(key)
}

fn item(object: &AnyObject) -> Option<MetadataItem> {
    let item = object.downcast_ref::<NSMetadataItem>()?;
    // SAFETY: constant attribute names Foundation exports.
    let (path, size, changed, tree) = unsafe {
        (
            NSMetadataItemPathKey,
            NSMetadataItemFSSizeKey,
            NSMetadataItemFSContentChangeDateKey,
            NSMetadataItemContentTypeTreeKey,
        )
    };
    let path = value(item, path)?.downcast::<NSString>().ok()?.to_string();
    let folder = value(item, tree)
        .and_then(|tree| tree.downcast::<NSArray>().ok())
        .is_some_and(|tree| {
            tree.iter().any(|kind| {
                kind.downcast_ref::<NSString>()
                    .is_some_and(|kind| kind.to_string() == FOLDER)
            })
        });
    let kind = if folder { Kind::Folder } else { Kind::File };
    let size = value(item, size)
        .and_then(|size| size.downcast::<NSNumber>().ok())
        .map_or(0, |size| size.unsignedLongLongValue());
    let modified = value(item, changed)
        .and_then(|date| date.downcast::<NSDate>().ok())
        .and_then(|date| Duration::try_from_secs_f64(date.timeIntervalSince1970()).ok())
        .map(|since| UNIX_EPOCH + since)
        .filter(|_| kind == Kind::File);
    Some(MetadataItem {
        path: PathBuf::from(path),
        kind,
        size,
        modified,
    })
}

fn items(objects: Option<Retained<AnyObject>>) -> Vec<MetadataItem> {
    objects
        .and_then(|objects| objects.downcast::<NSArray>().ok())
        .map(|objects| objects.iter().filter_map(|object| item(&object)).collect())
        .unwrap_or_default()
}

fn update_items(notification: &NSNotification, key: &NSString) -> Vec<MetadataItem> {
    items(
        notification
            .userInfo()
            .and_then(|info| info.objectForKey(key)),
    )
}

/// A running Spotlight query; its updates come on its operation queue until it drops, which stops it.
pub struct MetadataQuery {
    listener: Listener,
    _running: Option<Running>,
}

impl MetadataQuery {
    pub fn start(query: &Query, on_update: impl FnMut(Update) + Send + 'static) -> Self {
        let listener = Listener::new(on_update);
        let heard = listener.clone();
        let scoped = query.scope.is_some();
        let Some(predicate) = query_predicate(query) else {
            listener.deliver(Update::Failed("Spotlight cannot read the predicate".into()));
            return Self {
                listener,
                _running: None,
            };
        };
        let running = run(&predicate, query.scope.as_deref(), move |event| {
            match event {
                Event::Gathered(query) => {
                    query.disableUpdates();
                    let found = items(Some(query.results().into()));
                    query.enableUpdates();
                    // Spotlight answers nothing for a folder it does not index: the caller cannot trust it.
                    let complete = !scoped || !found.is_empty();
                    heard.deliver(Update::Added(found));
                    heard.deliver(Update::Gathered { complete });
                }
                Event::Updated(notification) => {
                    // SAFETY: constant user-info keys Foundation exports.
                    let (added, changed, removed) = unsafe {
                        (
                            NSMetadataQueryUpdateAddedItemsKey,
                            NSMetadataQueryUpdateChangedItemsKey,
                            NSMetadataQueryUpdateRemovedItemsKey,
                        )
                    };
                    let gone = update_items(notification, removed);
                    for update in [
                        Update::Added(update_items(notification, added)),
                        Update::Changed(update_items(notification, changed)),
                        Update::Removed(gone.into_iter().map(|item| item.path).collect()),
                    ] {
                        heard.deliver(update);
                    }
                }
                Event::Refused => {
                    heard.deliver(Update::Failed("Spotlight refused the query".into()));
                }
            }
        });
        Self {
            listener,
            _running: Some(running),
        }
    }
}

impl Drop for MetadataQuery {
    fn drop(&mut self) {
        self.listener.close();
    }
}

pub fn available() -> bool {
    true
}

pub fn tags(scope: Option<&Path>) -> Option<Vec<String>> {
    let (sender, answer) = mpsc::channel();
    let _running = run(
        &predicate(&format!("{TAGS} LIKE %@"), "*"),
        scope,
        move |event| {
            let tags = match event {
                Event::Gathered(query) => Some(tags_of(query)),
                Event::Updated(_) => return,
                Event::Refused => None,
            };
            let _ = sender.send(tags);
        },
    );
    let tags = answer.recv_timeout(TIMEOUT).ok().flatten()?;
    // Spotlight answers nothing for a folder it does not index, as for one without tags: the caller looks itself.
    (scope.is_none() || !tags.is_empty()).then_some(tags)
}

fn tags_of(query: &NSMetadataQuery) -> Vec<String> {
    let key = NSString::from_str(TAGS);
    query.disableUpdates();
    let mut tags: Vec<String> = Vec::new();
    for at in 0..query.resultCount() {
        let names = query
            .valueOfAttribute_forResultAtIndex(&key, at)
            .and_then(|names| names.downcast::<NSArray>().ok());
        for name in names.iter().flat_map(|names| names.iter()) {
            if let Some(name) = name.downcast_ref::<NSString>().map(NSString::to_string)
                && !tags.contains(&name)
            {
                tags.push(name);
            }
        }
    }
    query.enableUpdates();
    tags
}

/// Spotlight keeps no folder totals: callers measure the folders themselves.
pub fn folder_sizes(folders: &[PathBuf]) -> Vec<Option<FolderSize>> {
    vec![None; folders.len()]
}
