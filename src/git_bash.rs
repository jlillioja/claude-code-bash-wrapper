//! Finding the real Git Bash, wherever Git for Windows is installed, and never this wrapper itself.
//!
//! In order: `BASH_WRAPPER_REAL_BASH`; Git for Windows' registry entry (machine, then user install); the Git that
//! `git.exe` on PATH belongs to; the usual install folders (Program Files, the per-user folder, Scoop).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub fn find() -> Option<PathBuf> {
    let own = std::env::current_exe().ok().and_then(|path| path.canonicalize().ok());
    let sources = Sources {
        override_path: std::env::var_os("BASH_WRAPPER_REAL_BASH"),
        registry_install_paths: registry::git_install_paths(),
        path_variable: std::env::var_os("PATH"),
        program_files: ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
            .iter()
            .filter_map(std::env::var_os)
            .collect(),
        local_app_data: std::env::var_os("LOCALAPPDATA"),
        user_profile: std::env::var_os("USERPROFILE"),
    };
    candidates(&sources)
        .into_iter()
        .find(|candidate| candidate.is_file() && candidate.canonicalize().ok() != own)
}

pub struct Sources {
    pub override_path: Option<OsString>,
    pub registry_install_paths: Vec<PathBuf>,
    pub path_variable: Option<OsString>,
    pub program_files: Vec<OsString>,
    pub local_app_data: Option<OsString>,
    pub user_profile: Option<OsString>,
}

/// Every place Git Bash might be, most specific first. The caller keeps the first that exists.
pub fn candidates(sources: &Sources) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = sources.override_path.iter().map(PathBuf::from).collect();
    let mut roots: Vec<PathBuf> = sources.registry_install_paths.clone();
    if let Some(path_variable) = &sources.path_variable {
        for directory in std::env::split_paths(path_variable) {
            if directory.join("git.exe").is_file() {
                roots.extend(git_roots_for(&directory));
            }
        }
    }
    roots.extend(sources.program_files.iter().map(|folder| Path::new(folder).join("Git")));
    roots.extend(
        sources
            .local_app_data
            .iter()
            .map(|folder| Path::new(folder).join("Programs").join("Git")),
    );
    roots.extend(
        sources
            .user_profile
            .iter()
            .map(|folder| Path::new(folder).join(r"scoop\apps\git\current")),
    );
    for root in roots {
        let bash = root.join("bin").join("bash.exe");
        if !found.contains(&bash) {
            found.push(bash);
        }
    }
    found
}

/// The Git for Windows folders a directory holding git.exe may belong to: `<root>\cmd`, `<root>\bin` or
/// `<root>\mingw64\bin`.
fn git_roots_for(directory: &Path) -> Vec<PathBuf> {
    directory.ancestors().skip(1).take(2).map(Path::to_path_buf).collect()
}

mod registry {
    use std::path::PathBuf;
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ,
    };

    pub fn git_install_paths() -> Vec<PathBuf> {
        [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
            .into_iter()
            .filter_map(|root| read_string(root, r"SOFTWARE\GitForWindows", "InstallPath"))
            .map(PathBuf::from)
            .collect()
    }

    fn read_string(root: HKEY, key: &str, value: &str) -> Option<String> {
        let key: Vec<u16> = key.encode_utf16().chain([0]).collect();
        let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let mut buffer = [0u16; 1024];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        let status = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != 0 {
            return None;
        }
        let length = (size as usize / 2).saturating_sub(1); // size counts bytes, including the terminating null
        Some(String::from_utf16_lossy(&buffer[..length]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none() -> Sources {
        Sources {
            override_path: None,
            registry_install_paths: vec![],
            path_variable: None,
            program_files: vec![],
            local_app_data: None,
            user_profile: None,
        }
    }

    #[test]
    fn override_comes_first_then_registry_then_defaults() {
        let sources = Sources {
            override_path: Some(r"D:\tools\bash.exe".into()),
            registry_install_paths: vec![PathBuf::from(r"E:\Git")],
            program_files: vec![r"C:\Program Files".into()],
            local_app_data: Some(r"C:\Users\me\AppData\Local".into()),
            user_profile: Some(r"C:\Users\me".into()),
            ..none()
        };
        assert_eq!(
            candidates(&sources),
            [
                r"D:\tools\bash.exe",
                r"E:\Git\bin\bash.exe",
                r"C:\Program Files\Git\bin\bash.exe",
                r"C:\Users\me\AppData\Local\Programs\Git\bin\bash.exe",
                r"C:\Users\me\scoop\apps\git\current\bin\bash.exe",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn no_duplicates() {
        let sources = Sources {
            registry_install_paths: vec![PathBuf::from(r"C:\Program Files\Git")],
            program_files: vec![r"C:\Program Files".into(), r"C:\Program Files".into()],
            ..none()
        };
        assert_eq!(
            candidates(&sources),
            [PathBuf::from(r"C:\Program Files\Git\bin\bash.exe")]
        );
    }

    #[test]
    fn git_on_path_points_at_its_install() {
        assert_eq!(
            git_roots_for(Path::new(r"D:\Apps\Git\cmd")),
            [PathBuf::from(r"D:\Apps\Git"), PathBuf::from(r"D:\Apps")]
        );
        assert_eq!(
            git_roots_for(Path::new(r"D:\Apps\Git\mingw64\bin"))[1],
            PathBuf::from(r"D:\Apps\Git")
        );
    }

    #[test]
    fn finds_an_installed_git_bash() {
        let found = find().expect("Git for Windows must be installed to run these tests");
        assert!(found.ends_with(r"bin\bash.exe"), "{}", found.display());
    }
}
