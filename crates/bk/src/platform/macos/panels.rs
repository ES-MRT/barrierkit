use std::cell::RefCell;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use futures_channel::oneshot;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSAlertThirdButtonReturn, NSColor, NSColorSampler,
    NSColorSpace, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSSavePanel, NSScreen,
    NSSharingService, NSSharingServiceNameComposeEmail, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSCocoaErrorDomain, NSDictionary, NSError, NSFilePathErrorKey, NSString, NSURL,
};

use super::with_runtime;
use crate::document::SaveChoice;
use crate::file_dialog::{ContentType, FileDialog};
use crate::i18n::text;
use crate::platform::WindowControls;

// AppKit shows a panel from the main thread, and the kit's `async` functions may run anywhere.
fn on_main<T: Send + 'static>(
    work: impl FnOnce(MainThreadMarker, oneshot::Sender<T>) + Send + 'static,
) -> oneshot::Receiver<T> {
    let (sender, receiver) = oneshot::channel();
    DispatchQueue::main().exec_async(move || match MainThreadMarker::new() {
        Some(mtm) => work(mtm, sender),
        None => drop(sender),
    });
    receiver
}

fn path_of(url: &NSURL) -> Option<PathBuf> {
    url.path().map(|path| PathBuf::from(path.to_string()))
}

pub async fn open_files(title: &str, multiple: bool, directory: bool) -> Option<Vec<PathBuf>> {
    let kinds = if directory {
        vec![ContentType::Folder]
    } else {
        Vec::new()
    };
    let dialog = FileDialog::open()
        .title(title)
        .allows_multiple_selection(multiple)
        .allowed_content_types(kinds);
    Some(run(dialog, None).await).filter(|paths| !paths.is_empty())
}

pub async fn save_file(title: &str, current_name: &str) -> Option<PathBuf> {
    run(FileDialog::save(current_name).title(title), None)
        .await
        .into_iter()
        .next()
}

// macOS always has its panels.
pub(crate) async fn present(dialog: FileDialog, window: &WindowControls) -> Option<Vec<PathBuf>> {
    Some(run(dialog, Some(window.surface_id.raw())).await)
}

fn chooses_files(dialog: &FileDialog) -> bool {
    !dialog.chooses_folders() || !dialog.extensions().is_empty()
}

// allowedContentTypes needs a UTType; the extension list does the same on every macOS the kit supports.
#[allow(deprecated)]
fn prepare(
    mtm: MainThreadMarker,
    dialog: &FileDialog,
) -> (Retained<NSSavePanel>, Option<Retained<NSOpenPanel>>) {
    let open = dialog
        .save_as
        .is_none()
        .then(|| NSOpenPanel::openPanel(mtm));
    let panel = match &open {
        Some(open) => Retained::into_super(open.clone()),
        None => NSSavePanel::savePanel(mtm),
    };
    panel.setMessage(Some(&NSString::from_str(&dialog.title)));
    if let Some(name) = &dialog.save_as {
        panel.setNameFieldStringValue(&NSString::from_str(name));
        panel.setCanCreateDirectories(true);
    }
    if let Some(open) = &open {
        open.setCanChooseFiles(chooses_files(dialog));
        open.setCanChooseDirectories(dialog.chooses_folders());
        open.setAllowsMultipleSelection(dialog.multiple);
    }
    let extensions: Vec<_> = dialog
        .extensions()
        .into_iter()
        .map(NSString::from_str)
        .collect();
    if !extensions.is_empty() {
        panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&extensions)));
    }
    if let Some(directory) = &dialog.directory {
        let path = NSString::from_str(&directory.to_string_lossy());
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&path)));
    }
    (panel, open)
}

// A sheet of its window when the runner knows it, a window of its own otherwise.
async fn run(dialog: FileDialog, window: Option<u64>) -> Vec<PathBuf> {
    on_main(move |mtm, sender| {
        let parent = window.and_then(|id| with_runtime(|runtime| runtime.window_of(id)).flatten());
        let sender = RefCell::new(Some(sender));
        let (panel, open) = prepare(mtm, &dialog);
        let finished = panel.clone();
        let block = RcBlock::new(move |response: NSModalResponse| {
            let chosen = match (&open, response == NSModalResponseOK) {
                (_, false) => Vec::new(),
                (Some(open), true) => open.URLs().iter().filter_map(|url| path_of(&url)).collect(),
                (None, true) => finished
                    .URL()
                    .and_then(|url| path_of(&url))
                    .into_iter()
                    .collect(),
            };
            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(chosen);
            }
        });
        match parent {
            Some(parent) => panel.beginSheetModalForWindow_completionHandler(&parent, &block),
            None => panel.beginWithCompletionHandler(&block),
        }
    })
    .await
    .unwrap_or_default()
}

pub(crate) async fn confirm_save(window: &WindowControls, name: &str) -> SaveChoice {
    let (id, name) = (window.surface_id.raw(), name.to_owned());
    on_main(move |mtm, sender| {
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(&text!(
            "save-changes-message",
            name = name
        )));
        alert.setInformativeText(&NSString::from_str(text!("save-changes-detail")));
        alert.addButtonWithTitle(&NSString::from_str(text!("save")));
        alert.addButtonWithTitle(&NSString::from_str(text!("cancel")));
        let discard = alert.addButtonWithTitle(&NSString::from_str(text!("dont-save")));
        discard.setKeyEquivalent(&NSString::from_str("d"));
        show(&alert, id, sender, |response| {
            if response == NSAlertFirstButtonReturn {
                SaveChoice::Save
            } else if response == NSAlertThirdButtonReturn {
                SaveChoice::DontSave
            } else {
                SaveChoice::Cancel
            }
        });
    })
    .await
    .unwrap_or(SaveChoice::Cancel)
}

fn show<T: 'static>(
    alert: &NSAlert,
    window: u64,
    sender: oneshot::Sender<T>,
    answer: impl Fn(NSModalResponse) -> T + 'static,
) {
    let sender = RefCell::new(Some(sender));
    let block = RcBlock::new(move |response: NSModalResponse| {
        if let Some(sender) = sender.borrow_mut().take() {
            let _ = sender.send(answer(response));
        }
    });
    let parent = with_runtime(|runtime| runtime.window_of(window)).flatten();
    match parent {
        Some(parent) => alert.beginSheetModalForWindow_completionHandler(&parent, Some(&block)),
        None => block.call((alert.runModal(),)),
    }
}

pub(crate) async fn save_failed(window: &WindowControls, path: &Path, error: &io::Error) {
    let (id, path, kind) = (window.surface_id.raw(), path.to_owned(), error.kind());
    let _ = on_main(move |mtm, sender| {
        let alert = NSAlert::alertWithError(&write_error(&path, kind), mtm);
        show(&alert, id, sender, |_| ());
    })
    .await;
}

// The codes of Foundation's FoundationErrors.h, which NSDocument's own errors carry: the system writes their texts.
fn write_error(path: &Path, kind: ErrorKind) -> Retained<NSError> {
    let code = match kind {
        ErrorKind::PermissionDenied => 513,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => 640,
        ErrorKind::ReadOnlyFilesystem => 642,
        _ => 512,
    };
    let path = NSString::from_str(&path.to_string_lossy());
    // SAFETY: the path of an error is a string.
    unsafe {
        let info = NSDictionary::from_slices(&[NSFilePathErrorKey], &[path.as_ref()]);
        NSError::errorWithDomain_code_userInfo(NSCocoaErrorDomain, code, Some(&info))
    }
}

pub(crate) fn mark_document(window: &WindowControls, edited: bool, url: Option<&Path>) {
    let (id, path) = (
        window.surface_id.raw(),
        url.map(|path| path.to_string_lossy().into_owned()),
    );
    DispatchQueue::main().exec_async(move || {
        let Some(found) = with_runtime(|runtime| runtime.window_of(id)).flatten() else {
            return;
        };
        found.setDocumentEdited(edited);
        let represented = path.map(|path| NSURL::fileURLWithPath(&NSString::from_str(&path)));
        found.setRepresentedURL(represented.as_deref());
    });
}

// macOS has no activation token: the system activates the app it launches.
pub fn activation_token(_app_id: &str) -> impl Future<Output = Option<String>> + use<> {
    std::future::ready(None)
}

/// `NSSharingServiceNameComposeEmail`: a new message in Mail with `paths` attached.
pub async fn compose_email(paths: Vec<PathBuf>) {
    DispatchQueue::main().exec_async(move || {
        let urls: Vec<_> = paths
            .iter()
            .map(|path| NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy())))
            .collect();
        // SAFETY: an array of URLs is an array of objects.
        let items: Retained<NSArray> =
            unsafe { Retained::cast_unchecked(NSArray::from_retained_slice(&urls)) };
        // SAFETY: AppKit initializes the service name before any app code runs.
        let name = unsafe { NSSharingServiceNameComposeEmail };
        match NSSharingService::sharingServiceNamed(name) {
            // SAFETY: the items are file URLs, which the compose email service takes.
            Some(service) => unsafe { service.performWithItems(&items) },
            None => tracing::warn!("BarrierKit: the system has no email service"),
        }
    });
}

/// `NSColorSampler`: AppKit's loupe over the whole screen, run by its `ColorSampler` service; `None` on Esc.
pub async fn pick_color() -> Option<ctdesign::Rgba> {
    on_main(|_, sender| {
        let sender = RefCell::new(Some(sender));
        let handler = RcBlock::new(move |picked: *mut NSColor| {
            // SAFETY: AppKit passes a valid color or nil.
            let color = unsafe { picked.as_ref() }
                .and_then(|color| color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
                .map(|color| ctdesign::Rgba {
                    r: color.redComponent() as f32,
                    g: color.greenComponent() as f32,
                    b: color.blueComponent() as f32,
                    a: color.alphaComponent() as f32,
                });
            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(color);
            }
        });
        // SAFETY: the handler is a block taking the picked color; AppKit retains the sampler until it answers.
        unsafe { NSColorSampler::new().showSamplerWithSelectionHandler(&handler) };
    })
    .await
    .ok()
    .flatten()
}

pub async fn open_uri(uri: &str, _ask: bool) {
    let uri = uri.to_owned();
    DispatchQueue::main().exec_async(move || {
        let opened = NSURL::URLWithString(&NSString::from_str(&uri))
            .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
        if !opened {
            tracing::warn!(uri, "BarrierKit: the system could not open the address");
        }
    });
}

pub async fn set_desktop_image(path: PathBuf) {
    DispatchQueue::main().exec_async(move || {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let workspace = NSWorkspace::sharedWorkspace();
        for screen in NSScreen::screens(mtm) {
            // SAFETY: an empty dictionary has the option dictionary's type; the URL and the screen outlive the call.
            let set = unsafe {
                workspace.setDesktopImageURL_forScreen_options_error(
                    &url,
                    &screen,
                    &NSDictionary::new(),
                )
            };
            if let Err(error) = set {
                tracing::warn!(%error, "BarrierKit: the desktop picture was not set");
            }
        }
    });
}

// macOS has no app chooser for a file: it opens in its default app.
pub async fn open_file(path: PathBuf, ask: bool) {
    open_uri(&crate::portal::file_uri(&path), ask).await;
}

/// macOS has no print portal: LaunchServices opens the file in its default app with the print event, as Finder's
/// File ▸ Print does (`LSOpenFromURLSpec` with `kLSLaunchAndPrint`); the app shows its own print dialog.
pub async fn print_file(path: PathBuf, _title: String) {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let items = NSArray::from_retained_slice(&[url]);
    let spec = LaunchUrlSpec {
        app: std::ptr::null(),
        items: Retained::as_ptr(&items).cast(),
        pass_through: std::ptr::null(),
        flags: LAUNCH_DEFAULTS | LAUNCH_AND_PRINT,
        context: std::ptr::null_mut(),
    };
    // SAFETY: the spec matches LSLaunchURLSpec (LSOpenDeprecated.h); the array of URLs lives through the call, which
    // copies what it keeps, and a null app means each item's default app.
    let status = unsafe { LSOpenFromURLSpec(&spec, std::ptr::null_mut()) };
    if status != 0 {
        tracing::warn!(
            status,
            "BarrierKit: LaunchServices could not print the file"
        );
    }
}

// LSLaunchURLSpec and its flags (LSOpenDeprecated.h); deprecated, yet the only way to send the print event without
// Apple Events permission.
#[repr(C)]
struct LaunchUrlSpec {
    app: *const std::ffi::c_void,
    items: *const std::ffi::c_void,
    pass_through: *const std::ffi::c_void,
    flags: u32,
    context: *mut std::ffi::c_void,
}
const LAUNCH_DEFAULTS: u32 = 0x0000_0001;
const LAUNCH_AND_PRINT: u32 = 0x0000_0002;

// SAFETY: the signature is LSOpenDeprecated.h's.
#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn LSOpenFromURLSpec(spec: *const LaunchUrlSpec, launched: *mut *const std::ffi::c_void)
    -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_says_which_file_was_not_saved_and_why() {
        let said = |kind| {
            let error = write_error(Path::new("/tmp/Notes.txt"), kind);
            error.localizedDescription().to_string()
        };
        let kinds = [
            ErrorKind::PermissionDenied,
            ErrorKind::StorageFull,
            ErrorKind::ReadOnlyFilesystem,
            ErrorKind::Other,
        ];
        let texts = kinds.map(said);
        assert!(
            texts.iter().all(|text| text.contains("Notes.txt")),
            "{texts:?}"
        );
        assert!((1..texts.len()).all(|end| !texts[..end].contains(&texts[end])));
    }
}
