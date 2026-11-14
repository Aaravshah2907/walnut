//! System clipboard and external $EDITOR integration for terminal ergonomics.

use std::fs;
use std::io::Write;
use std::process::Command;

/// Copies the given text string to the system clipboard.
/// Supports macOS (pbcopy), Wayland (wl-copy), and X11 (xclip / xsel).
pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let mut child = Command::new("pbcopy")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to run pbcopy: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        }
        child.wait().map_err(|e| e.to_string())?;
        return Ok(());
    }

    #[cfg(not(target_os = "macos"))]
    {
        // Try wl-copy first, then xclip, then xsel
        let candidates = [
            ("wl-copy", vec![]),
            ("xclip", vec!["-selection", "clipboard"]),
            ("xsel", vec!["--clipboard", "--input"]),
        ];
        for (cmd, args) in candidates {
            if let Ok(mut child) = Command::new(cmd).args(&args).stdin(std::process::Stdio::piped()).spawn() {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if child.wait().is_ok() {
                    return Ok(());
                }
            }
        }
        Err("No clipboard tool found (tried wl-copy, xclip, xsel)".to_string())
    }
}

/// Spawns the user's configured $EDITOR (or visual/nvim/vim/nano) on a temporary file
/// containing `initial_content`. Terminal suspension and restoration should be handled by the caller.
pub fn spawn_editor(initial_content: &str) -> Result<String, String> {
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "nano".to_string());

    let mut temp_path = std::env::temp_dir();
    temp_path.push(format!("walnut_note_{}.txt", std::process::id()));

    fs::write(&temp_path, initial_content).map_err(|e| format!("Failed to write temporary file: {e}"))?;

    let parts: Vec<&str> = editor.split_whitespace().collect();
    if parts.is_empty() {
        return Err("Empty EDITOR command".to_string());
    }

    let status = Command::new(parts[0])
        .args(&parts[1..])
        .arg(&temp_path)
        .status()
        .map_err(|e| format!("Failed to spawn editor '{editor}': {e}"))?;

    if !status.success() {
        let _ = fs::remove_file(&temp_path);
        return Err(format!("Editor exited with error code: {:?}", status.code()));
    }

    let edited = fs::read_to_string(&temp_path).map_err(|e| format!("Failed to read edited file: {e}"))?;
    let _ = fs::remove_file(&temp_path);

    Ok(edited.trim_end_matches(['\r', '\n']).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_without_panicking() {
        // In CI/headless environments, clipboard tool may be missing or return Err,
        // but it must never crash or panic.
        let _ = copy_to_clipboard("walnut test text");
    }
}
