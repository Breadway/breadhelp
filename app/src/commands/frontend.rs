//! Forward browser-page errors into breadd's local bug store via Rust.

/// Forward one frontend error into breadd's store through the Rust side.
#[tauri::command]
pub fn report_frontend_error(message: String, source: Option<String>) -> Result<(), String> {
    let message = message.trim();
    if message.is_empty() {
        return Ok(());
    }
    let mut text: String = message.chars().take(2000).collect();
    if let Some(src) = source
        .as_deref()
        .map(str::trim)
        .filter(|src| !src.is_empty())
    {
        let src: String = src.chars().take(200).collect();
        text = format!("{src}: {text}");
    }
    crate::breadbug::log("ERROR", &text);
    Ok(())
}
