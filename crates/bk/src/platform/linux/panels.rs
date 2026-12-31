use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ctdesign::{DIALOG_SHEET_HEIGHT, DIALOG_SHEET_WIDTH};
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use zbus::zvariant::Value;

use crate::app::defaults::app_id;
use crate::document::SaveChoice;
use crate::file_dialog::FileDialog;
use crate::i18n::text;
pub use crate::platform::linux::activation::activation_token;
use crate::platform::linux::portal::choose_or_unavailable;
pub use crate::platform::linux::portal::{
    compose_email, open_file, open_files, open_uri, pick_color, print_file, save_file,
    set_desktop_image,
};
use crate::platform::{PanelMaterial, WindowControls, WindowOptions};
use crate::styles::Theme;
use crate::views::feedback::{Alert, sheet_window_root};

pub(crate) async fn present(dialog: FileDialog, window: &WindowControls) -> Option<Vec<PathBuf>> {
    let mut options = HashMap::new();
    let method = match &dialog.save_as {
        Some(name) => {
            options.insert("current_name", Value::from(name.as_str()));
            "SaveFile"
        }
        None => {
            options.insert("multiple", Value::from(dialog.multiple));
            options.insert("directory", Value::from(dialog.chooses_folders()));
            "OpenFile"
        }
    };
    let extensions = dialog.extensions();
    if !extensions.is_empty() {
        let patterns = extensions.iter().map(|extension| (0u32, glob(extension)));
        let filter = (extensions.join(", "), patterns.collect::<Vec<_>>());
        options.insert("filters", Value::from(vec![filter]));
    }
    if let Some(directory) = &dialog.directory {
        let mut folder = directory.as_os_str().as_bytes().to_vec();
        folder.push(0);
        options.insert("current_folder", Value::from(folder));
    }
    let parent = window.export().await.unwrap_or_default();
    choose_or_unavailable(method, &parent, &dialog.title, options).await
}

// Portal globs are case-sensitive and the spec spells `*.[tT][xX][tT]` for any case, as macOS matches extensions.
fn glob(extension: &str) -> String {
    // A letter whose other case is two letters (ß, İ) stays as written: a bracket matches one character.
    let any_case = extension.chars().map(|letter| {
        let (mut lower, mut upper) = (letter.to_lowercase(), letter.to_uppercase());
        match (lower.next(), lower.next(), upper.next(), upper.next()) {
            (Some(lower), None, Some(upper), None) if letter.is_alphabetic() => {
                format!("[{lower}{upper}]")
            }
            _ => letter.to_string(),
        }
    });
    format!("*.{}", any_case.collect::<String>())
}

// The kit's own Alert in a sheet window stands in for NSAlert. None when its window closes before an answer.
async fn answer_to<T: Copy + 'static>(
    window: &WindowControls,
    alert: impl FnOnce(&dyn Fn(T) -> Callback<(), ()>) -> Alert,
) -> Option<T> {
    let (sender, receiver) = futures_channel::oneshot::channel();
    let sender = Rc::new(RefCell::new(Some(sender)));
    let answer = |choice: T| {
        let sender = Rc::downgrade(&sender);
        Callback::new(move |_: ()| {
            if let Some(sender) = sender.upgrade()
                && let Some(sender) = sender.borrow_mut().take()
            {
                let _ = sender.send(choice);
            }
        })
    };
    let content = State::create_global(alert(&answer).into_element());
    let opened: Rc<RefCell<Option<WindowControls>>> = Rc::default();
    let registered = opened.clone();
    window.open_sheet(
        AppComponent::from(move || {
            // The sheet owns the sender: closing it with its parent ends the wait.
            let _ = &sender;
            sheet_window_root(
                content,
                &Theme::tengen(),
                &registered,
                &Rc::default(),
                None,
                PanelMaterial::Sheet,
            )
        }),
        WindowOptions::new("", app_id()).size((DIALOG_SHEET_WIDTH, DIALOG_SHEET_HEIGHT)),
    );
    let choice = receiver.await.ok();
    if let Some(sheet) = opened.borrow_mut().take() {
        sheet.close();
    }
    choice
}

pub(crate) async fn confirm_save(window: &WindowControls, name: &str) -> SaveChoice {
    // The buttons keep the macOS order.
    answer_to(window, |answer| {
        Alert::new(
            text!("save-changes-message", name = name),
            text!("save-changes-detail"),
        )
        .confirm(text!("save"), answer(SaveChoice::Save))
        .add_button(text!("dont-save"), answer(SaveChoice::DontSave))
        .cancel(text!("cancel"), answer(SaveChoice::Cancel))
    })
    .await
    .unwrap_or(SaveChoice::Cancel)
}

pub(crate) async fn save_failed(window: &WindowControls, path: &Path, error: &io::Error) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    answer_to(window, |answer| {
        Alert::new(text!("save-failed-message", name = name), error.to_string())
            .confirm(text!("ok"), answer(()))
            .cancel(text!("ok"), answer(()))
            .single_button()
    })
    .await;
}

pub(crate) fn mark_document(_window: &WindowControls, _edited: bool, _url: Option<&Path>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glob_matches_either_case_of_each_letter_that_has_one() {
        assert_eq!(glob("tar.gz"), "*.[tT][aA][rR].[gG][zZ]");
        assert_eq!(glob("maß2"), "*.[mM][aA]ß2");
    }
}
