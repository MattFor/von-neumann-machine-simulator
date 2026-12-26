use std::path::Path;

// Far above any program or set the app writes; a wrong pick must not fill the memory.
pub const FILE_LIMIT: u64 = 16 * 1024 * 1024;
pub const TOO_LARGE: &str = "the file is larger than 16 MB";

#[cfg(not(target_arch = "wasm32"))]
fn read(path: &Path) -> anyhow::Result<Vec<u8>> {
    use std::io::Read;

    let mut bytes = Vec::new();

    std::fs::File::open(path)?
        .take(FILE_LIMIT + 1)
        .read_to_end(&mut bytes)?;

    Ok(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn write_text(path: &Path, text: &str) -> anyhow::Result<()> {
    Ok(std::fs::write(path, text)?)
}

#[cfg(target_arch = "wasm32")]
pub use crate::web::download as write_text;
#[cfg(target_arch = "wasm32")]
use crate::web::read;

pub fn read_text(path: &Path) -> anyhow::Result<String> {
    let bytes = read(path)?;

    anyhow::ensure!(bytes.len() as u64 <= FILE_LIMIT, TOO_LARGE);

    // Notepad may put a byte order mark in front.
    Ok(String::from_utf8(bytes)?
        .trim_start_matches('\u{feff}')
        .to_string())
}

// Named after the process too, so two checkouts testing at once never share a file.
#[cfg(test)]
pub fn temp_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("vnm-test-{}-{name}", std::process::id()))
}

/**
 * Take a string num representation f.e 1234 or 0x1234
 * Strip 0x or 0X prefix if present
 * Parse the value and returnf if successful; otherwise None
 */
pub fn parse_value(raw: &str) -> Option<i32> {
    let raw = raw.trim();

    match raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        Some(hex) => i32::from_str_radix(hex, 16).ok(),
        None => raw.parse().ok(),
    }
}
