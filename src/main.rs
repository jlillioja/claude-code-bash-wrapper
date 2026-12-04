//! A stand-in bash.exe for Claude Code on Windows that delivers `bash -c` commands to Git Bash unchanged.
//!
//! Git Bash's runtime (MSYS) rebuilds argv from the Windows command line it is started with, and in doing so turns
//! every `\\` into `\` and cuts a long argument at 8,186 characters. So the Bash tool's commands lose backslashes, or
//! their tail, before bash parses them. This program reads its arguments with the standard Windows rules, which keep
//! them, writes the `-c` command to a temp file, and runs Git Bash on `. '<file>'`: a short command line with no
//! backslashes left to lose. Every other argument passes through.
//!
//! Set `CLAUDE_CODE_GIT_BASH_PATH` to this program's absolute path (the file must be named bash.exe).
//! `BASH_WRAPPER_REAL_BASH` names the Git Bash to run; otherwise it is found (see `git_bash`).

mod arguments;
mod command_file;
mod git_bash;
mod windows;

use std::ffi::OsString;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let mut arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(real_bash) = git_bash::find() else {
        eprintln!(
            "bash wrapper: Git Bash not found. Install Git for Windows, or set BASH_WRAPPER_REAL_BASH to its bash.exe \
             (usually C:\\Program Files\\Git\\bin\\bash.exe)."
        );
        return ExitCode::from(127);
    };

    let directory = command_file::directory();
    let mut written = None;
    if let Some(index) = arguments::command_index(&arguments) {
        match command_file::write(&directory, &arguments[index]) {
            Ok(path) => {
                arguments[index] = command_file::source_command(&path).into();
                written = Some(path);
            }
            Err(error) => {
                eprintln!("bash wrapper: could not write the command file ({error}); passing it through as is")
            }
        }
    }

    let mut bash = Command::new(&real_bash);
    bash.args(&arguments);
    if !windows::has_console_window() {
        // Claude Code starts us without a console window; bash would otherwise get a new, visible one that pops up
        // in front of the user's windows on every command.
        use std::os::windows::process::CommandExt;
        bash.creation_flags(windows::CREATE_NO_WINDOW);
    }
    let job = windows::kill_on_close_job();
    let status = bash.spawn().and_then(|mut child| {
        windows::assign_to_job(job, &child);
        child.wait()
    });

    if let Some(path) = written {
        let _ = std::fs::remove_file(path);
    }
    command_file::remove_stale(&directory);

    match status {
        Ok(status) => ExitCode::from(arguments::exit_code(status.code())),
        Err(error) => {
            eprintln!("bash wrapper: could not start {}: {error}", real_bash.display());
            ExitCode::from(127)
        }
    }
}
