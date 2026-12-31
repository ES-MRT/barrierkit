use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationDelegate, NSApplicationTerminateReply, NSMenuItem,
};
use objc2_foundation::{NSArray, NSNotification, NSObject, NSObjectProtocol, NSURL};

use crate::app::primary_requests;
use crate::document::{OpenedUrl, deliver_open, review_unsaved};
use crate::platform::macos::{drop_runtime, menu, reopen, windowless, with_runtime};
use crate::portal::file_uri;

define_class!(
    // The app answers Finder, `open` and Cmd-Q here.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKApplicationDelegate"]
    struct AppDelegate;

    // SAFETY: AppDelegate is an NSObject subclass.
    unsafe impl NSObjectProtocol for AppDelegate {}

    // The menu bar's Copy goes to the first responder, so AppKit fills the Edit menu; the delegate ends that chain.
    impl AppDelegate {
        #[unsafe(method(copy:))]
        fn copy(&self, sender: Option<&AnyObject>) {
            if let Some(item) = sender.and_then(|sender| sender.downcast_ref::<NSMenuItem>()) {
                menu::fire_item(item, None);
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            menu::validates(item, None)
        }
    }

    // SAFETY: each method keeps the selector and signature of NSApplicationDelegate.
    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _: &NSApplication, urls: &NSArray<NSURL>) {
            let urls = urls.iter().map(|url| opened(&url));
            // The first window starts on what a second run asked for (`Instance::take_open`), so with none left the
            // files wait there and no window opens empty beside theirs.
            match primary_requests().filter(|_| windowless()) {
                Some(requests) => {
                    if let Ok(mut pending) = requests.lock() {
                        pending.uris.extend(urls.map(uri));
                    }
                }
                None => urls.for_each(deliver_open),
            }
            if !reopen() {
                show_changes();
            }
        }

        // With no window left, the Dock icon opens one, as Finder's; a minimized window is AppKit's to bring back.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _: &NSApplication, visible: bool) -> bool {
            visible || !reopen()
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _: &NSNotification) {
            crate::app::defaults::flush_app_storage();
            drop_runtime();
        }

        // Unsaved documents ask first; the last answer quits again. The answer comes inside a runner's call, which must
        // end before the app does.
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            let asked = review_unsaved(|| {
                DispatchQueue::main().exec_async(|| {
                    if let Some(mtm) = MainThreadMarker::new() {
                        NSApplication::sharedApplication(mtm).terminate(None);
                    }
                });
            });
            if !asked {
                return NSApplicationTerminateReply::TerminateNow;
            }
            show_changes();
            NSApplicationTerminateReply::TerminateCancel
        }
    }
);

fn show_changes() {
    with_runtime(|runtime| {
        runtime.poll_all();
        runtime.redraw_all();
    });
}

fn uri(url: OpenedUrl) -> String {
    match url {
        OpenedUrl::File(path) => file_uri(&path),
        OpenedUrl::Other(text) => text,
    }
}

fn opened(url: &NSURL) -> OpenedUrl {
    match url.isFileURL().then(|| url.path()).flatten() {
        Some(path) => OpenedUrl::File(path.to_string().into()),
        None => OpenedUrl::Other(
            url.absoluteString()
                .map(|text| text.to_string())
                .unwrap_or_default(),
        ),
    }
}

pub(super) fn install(mtm: MainThreadMarker, application: &NSApplication) {
    let delegate: Retained<AppDelegate> = {
        let this = AppDelegate::alloc(mtm).set_ivars(());
        // SAFETY: init is NSObject's initializer, called once on the allocated object.
        unsafe { msg_send![super(this), init] }
    };
    application.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // NSApplication keeps its delegate unretained; this one lives as long as the process.
    std::mem::forget(delegate);
}
