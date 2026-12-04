//! The temp file that carries a `-c` command to bash, so its text never crosses a Windows command line.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Files older than this were left by a wrapper that was killed before it could delete them.
const STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

pub fn directory() -> PathBuf {
    std::env::temp_dir().join("claude-code-bash-wrapper")
}

pub fn write(directory: &Path, command: &OsString) -> io::Result<PathBuf> {
    let text = command
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "command is not valid Unicode"))?;
    fs::create_dir_all(directory)?;
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let path = directory.join(format!("cmd-{}-{nanos}.sh", std::process::id()));
    fs::write(&path, text.as_bytes())?;
    Ok(path)
}

/// `. 'C:/.../cmd.sh'`: forward slashes, so nothing in it is a backslash for Git Bash to collapse.
pub fn source_command(path: &Path) -> String {
    let posix = path.to_string_lossy().replace('\\', "/").replace('\'', r"'\''");
    format!(". '{posix}'")
}

pub fn remove_stale(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else { return };
    for entry in entries.flatten() {
        let age = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        if age.is_some_and(|age| age > STALE_AFTER) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_command_has_no_backslashes() {
        let command = source_command(Path::new(r"C:\Users\o'neil\Temp\cmd.sh"));
        assert_eq!(command, r". 'C:/Users/o'\''neil/Temp/cmd.sh'");
    }
}
