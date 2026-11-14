//! Interactive file browser widget: lists directory contents, sorts directories first,
//! handles file extension filtering, parent folder traversal, and hidden file toggles.

use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Directory,
    RegularFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub kind: FileKind,
    pub size_bytes: u64,
    pub is_parent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePickerMode {
    Open,
    Save,
}

#[derive(Debug, Clone)]
pub struct FilePickerState {
    pub cwd: PathBuf,
    pub entries: Vec<FileEntry>,
    pub selected: usize,
    pub show_hidden: bool,
    pub allowed_extensions: Vec<String>,
    pub mode: FilePickerMode,
    pub save_filename: String,
    pub editing_filename: bool,
}

impl FilePickerState {
    pub fn new(start_dir: Option<PathBuf>, allowed_extensions: Vec<String>, mode: FilePickerMode) -> Self {
        let cwd = start_dir
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        let mut state = FilePickerState {
            cwd,
            entries: Vec::new(),
            selected: 0,
            show_hidden: false,
            allowed_extensions,
            mode,
            save_filename: String::new(),
            editing_filename: mode == FilePickerMode::Save,
        };
        state.refresh();
        state
    }

    pub fn refresh(&mut self) {
        let mut entries = Vec::new();

        // 1. Parent entry '..' if not at root
        if let Some(parent) = self.cwd.parent() {
            entries.push(FileEntry {
                name: "..".to_string(),
                path: parent.to_path_buf(),
                kind: FileKind::Directory,
                size_bytes: 0,
                is_parent: true,
            });
        }

        if let Ok(read_dir) = fs::read_dir(&self.cwd) {
            let mut dirs = Vec::new();
            let mut files = Vec::new();

            for item in read_dir.flatten() {
                let name = item.file_name().to_string_lossy().to_string();
                if !self.show_hidden && name.starts_with('.') {
                    continue;
                }

                let path = item.path();
                let is_dir = path.is_dir();
                let size = if is_dir { 0 } else { item.metadata().map(|m| m.len()).unwrap_or(0) };

                if is_dir {
                    dirs.push(FileEntry {
                        name,
                        path,
                        kind: FileKind::Directory,
                        size_bytes: 0,
                        is_parent: false,
                    });
                } else {
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    if self.allowed_extensions.is_empty()
                        || self.allowed_extensions.iter().any(|allowed| allowed.eq_ignore_ascii_case(&ext))
                    {
                        files.push(FileEntry {
                            name,
                            path,
                            kind: FileKind::RegularFile,
                            size_bytes: size,
                            is_parent: false,
                        });
                    }
                }
            }

            dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

            entries.extend(dirs);
            entries.extend(files);
        }

        self.entries = entries;
        if self.selected >= self.entries.len() {
            self.selected = self.entries.len().saturating_sub(1);
        }
    }

    pub fn select_next(&mut self) {
        if !self.entries.is_empty() {
            self.selected = (self.selected + 1).min(self.entries.len() - 1);
        }
    }

    pub fn select_prev(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub fn toggle_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        self.refresh();
    }

    pub fn ascend_parent(&mut self) {
        if let Some(parent) = self.cwd.parent().map(|p| p.to_path_buf()) {
            self.cwd = parent;
            self.selected = 0;
            self.refresh();
        }
    }

    pub fn descend(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.cwd = path;
            self.selected = 0;
            self.refresh();
        }
    }

    pub fn selected_entry(&self) -> Option<&FileEntry> {
        self.entries.get(self.selected)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn file_picker_lists_and_filters_files() {
        let temp = std::env::temp_dir().join(format!("walnut_fp_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&temp);

        let sub_dir = temp.join("sub_folder");
        let _ = fs::create_dir_all(&sub_dir);
        let _ = fs::write(temp.join("report.csv"), "test csv content");
        let _ = fs::write(temp.join("notes.txt"), "ignored text");
        let _ = fs::write(temp.join(".hidden_file.csv"), "hidden");

        let mut fp = FilePickerState::new(Some(temp.clone()), vec!["csv".into()], FilePickerMode::Open);

        // Subdirectory and csv should exist; txt and dotfiles should not (hidden=false)
        assert!(fp.entries.iter().any(|e| e.name == "sub_folder" && e.kind == FileKind::Directory));
        assert!(fp.entries.iter().any(|e| e.name == "report.csv" && e.kind == FileKind::RegularFile));
        assert!(!fp.entries.iter().any(|e| e.name == "notes.txt"));
        assert!(!fp.entries.iter().any(|e| e.name == ".hidden_file.csv"));

        // Toggle hidden
        fp.toggle_hidden();
        assert!(fp.entries.iter().any(|e| e.name == ".hidden_file.csv"));

        // Navigation
        fp.select_next();
        assert!(fp.selected > 0 || fp.entries.len() <= 1);
        fp.select_prev();
        assert_eq!(fp.selected, 0);

        // Descend and Ascend
        fp.descend(sub_dir);
        assert_eq!(fp.cwd.file_name().unwrap(), "sub_folder");
        fp.ascend_parent();
        assert_eq!(fp.cwd, temp);

        let _ = fs::remove_dir_all(&temp);
    }
}
