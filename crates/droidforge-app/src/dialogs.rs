//! Cross-platform native OS file, folder, and confirmation dialogs backed by `rfd`.
//!
//! All dialog calls are designed to run off the GPUI UI thread (e.g. via
//! `cx.background_executor().spawn(...)`) so the interface never freezes.

use std::path::PathBuf;

use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

/// Prompt the user to select an existing Android Gradle project directory.
pub fn pick_project_folder() -> Option<PathBuf> {
    FileDialog::new()
        .set_title("Open Android Project Folder")
        .pick_folder()
}

/// Prompt the user to select an `.apk` or `.aab` artifact to install.
pub fn pick_apk_or_aab_file() -> Option<PathBuf> {
    FileDialog::new()
        .set_title("Select APK or AAB Artifact")
        .add_filter("Android Packages", &["apk", "aab"])
        .pick_file()
}

/// Prompt the user to select a source or configuration file to inspect/edit.
pub fn pick_source_file() -> Option<PathBuf> {
    FileDialog::new()
        .set_title("Open Source File")
        .add_filter(
            "Android Source & Config",
            &["kt", "kts", "java", "xml", "json", "toml", "gradle", "txt"],
        )
        .pick_file()
}

/// Prompt the user to choose a destination file for exporting Logcat output.
pub fn pick_logcat_export_path() -> Option<PathBuf> {
    FileDialog::new()
        .set_title("Export Logcat Output")
        .set_file_name("droidforge_logcat.log")
        .add_filter("Log files", &["log", "txt"])
        .save_file()
}

/// Prompt the user to confirm a destructive action (e.g. uninstall app or remove project).
pub fn confirm_destructive(title: &str, description: &str) -> bool {
    let result = MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(title)
        .set_description(description)
        .set_buttons(MessageButtons::YesNo)
        .show();
    matches!(result, MessageDialogResult::Yes)
}

/// Prompt the user to choose a destination path when saving a source file (`Save As`).
pub fn pick_save_source_file(suggested_name: &str) -> Option<PathBuf> {
    FileDialog::new()
        .set_title("Save Source File As")
        .set_file_name(suggested_name)
        .save_file()
}

/// Prompt the user to pick a directory (e.g. Android SDK root or JDK home).
pub fn pick_directory(title: &str) -> Option<PathBuf> {
    FileDialog::new().set_title(title).pick_folder()
}

/// Prompt the user to pick an executable file (e.g. adb, emulator, scrcpy).
pub fn pick_executable(title: &str) -> Option<PathBuf> {
    FileDialog::new().set_title(title).pick_file()
}
