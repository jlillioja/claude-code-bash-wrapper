//! End-to-end tests: the built wrapper, started the way Claude Code starts it, running the real Git Bash.
//! Rust passes argv with the standard Windows quoting, as Claude Code does, so these calls see what the tool sees.
//! Needs Git for Windows.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

fn wrapper() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bash"));
    command.creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null());
    command
}

fn output(arguments: &[&str]) -> Output {
    wrapper().args(arguments).output().unwrap()
}

fn stdout(arguments: &[&str]) -> String {
    let result = output(arguments);
    assert!(
        result.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

/// What the Bash tool sends: the command inside `eval '...'`, each `'` written as `'"'"'`.
fn claude_code_shaped(command: &str) -> String {
    format!("{{ eval '{}'; }}", command.replace('\'', r#"'"'"'"#))
}

fn scratch_directory() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let directory = std::env::temp_dir().join(format!(
        "claude-code-bash-wrapper-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

fn posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

mod keeps_text_intact {
    use super::*;

    #[test]
    fn double_backslash() {
        assert_eq!(stdout(&["-c", r"printf '%s' 'x\\y'"]), r"x\\y");
    }

    #[test]
    fn quoted_heredoc_is_verbatim() {
        let body = "x = 'a\\\\'\ny = \"it's\"\nz = r'\\n\\t'\n";
        let command = claude_code_shaped(&format!("cat <<'EOF'\n{body}EOF"));
        assert_eq!(stdout(&["-c", "-l", &command]), body);
    }

    #[test]
    fn backslashes_before_quotes() {
        let command = claude_code_shaped(r#"printf '%s|' "a\\" 'b\'"#);
        assert_eq!(stdout(&["-c", &command]), r"a\|b\|");
    }

    #[test]
    fn escaped_double_quotes() {
        assert_eq!(stdout(&["-c", r#"printf '%s' "say \"hi\"""#]), r#"say "hi""#);
    }

    #[test]
    fn unicode() {
        assert_eq!(stdout(&["-c", "printf '%s' 'café ✓'"]), "café ✓");
    }

    #[test]
    fn command_past_git_bash_length_limit() {
        // Git Bash cuts a -c argument at 8,186 characters; a native program accepts the full 32K command line.
        let command = format!("s='{}'; printf '%s' ${{#s}}", "x".repeat(20_000));
        assert_eq!(stdout(&["-c", &command]), "20000");
    }
}

mod behaves_like_bash {
    use super::*;

    #[test]
    fn exit_code() {
        assert_eq!(output(&["-c", "exit 7"]).status.code(), Some(7));
    }

    #[test]
    fn stdin_passes_through() {
        let mut child = wrapper()
            .args(["-c", "cat"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child.stdin.take().unwrap().write_all(b"piped\n").unwrap();
        assert_eq!(child.wait_with_output().unwrap().stdout, b"piped\n");
    }

    #[test]
    fn positional_arguments() {
        assert_eq!(
            stdout(&["-c", r#"printf '%s' "$0 $1 $#""#, "name", "first"]),
            "name first 1"
        );
    }

    #[test]
    fn claude_code_call_shape() {
        assert_eq!(stdout(&["-c", "-l", r"printf '%s' 'x\\y'"]), r"x\\y");
    }

    #[test]
    fn flag_cluster_and_option_values() {
        assert_eq!(stdout(&["-lc", r"echo \\"]), "\\\n");
        assert_eq!(stdout(&["-o", "errexit", "-c", "echo ok"]), "ok\n");
    }

    #[test]
    fn working_directory() {
        let directory = scratch_directory();
        let result = wrapper()
            .args(["-c", "pwd -W"])
            .current_dir(&directory)
            .output()
            .unwrap();
        let reported = String::from_utf8(result.stdout).unwrap();
        assert_eq!(
            Path::new(reported.trim()).canonicalize().unwrap(),
            directory.canonicalize().unwrap()
        );
    }

    #[test]
    fn calls_without_a_command_pass_through() {
        assert!(stdout(&["--version"]).contains("GNU bash"));
    }

    #[test]
    fn command_file_is_removed() {
        let temp = scratch_directory();
        let result = wrapper()
            .args(["-c", "true"])
            .env("TEMP", &temp)
            .env("TMP", &temp)
            .output()
            .unwrap();
        assert!(result.status.success());
        let left: Vec<_> = std::fs::read_dir(temp.join("claude-code-bash-wrapper"))
            .unwrap()
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }
}

mod finds_git_bash {
    use super::*;

    #[test]
    fn never_runs_itself() {
        let result = wrapper()
            .args(["-c", "echo ok"])
            .env("BASH_WRAPPER_REAL_BASH", env!("CARGO_BIN_EXE_bash"))
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&result.stdout), "ok\n");
    }

    #[test]
    fn a_missing_override_falls_back() {
        let result = wrapper()
            .args(["-c", "echo ok"])
            .env("BASH_WRAPPER_REAL_BASH", r"C:\nowhere\bash.exe")
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&result.stdout), "ok\n");
    }
}

mod windows_and_processes {
    use super::*;

    /// Started hidden, as Claude Code starts it, bash must not get a visible console: it popped up in front of the
    /// user's windows on every command. A failure here flashes a console window on screen once.
    #[test]
    fn bash_console_stays_hidden() {
        let directory = scratch_directory();
        let probe = directory.join("probe.ps1");
        std::fs::write(
            &probe,
            "Add-Type -Name W -Namespace Probe -MemberDefinition '\
             [DllImport(\"kernel32.dll\")] public static extern IntPtr GetConsoleWindow();\
             [DllImport(\"user32.dll\")] public static extern bool IsWindowVisible(IntPtr h);'\n\
             [Probe.W]::IsWindowVisible([Probe.W]::GetConsoleWindow())\n",
        )
        .unwrap();
        let command = format!(
            "powershell -NoProfile -ExecutionPolicy Bypass -File '{}'",
            posix(&probe)
        );
        for flags in [CREATE_NO_WINDOW, DETACHED_PROCESS] {
            let result = Command::new(env!("CARGO_BIN_EXE_bash"))
                .args(["-c", "-l", &command])
                .creation_flags(flags)
                .output()
                .unwrap();
            assert_eq!(
                String::from_utf8_lossy(&result.stdout).trim(),
                "False",
                "flags {flags:#x}"
            );
        }
    }

    #[test]
    fn killing_the_wrapper_kills_bash() {
        let directory = scratch_directory();
        let marker = directory.join("survived");
        let mut child = wrapper()
            .args(["-c", &format!("sleep 3; touch '{}'", posix(&marker))])
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_secs(1));
        child.kill().unwrap(); // TerminateProcess on the wrapper alone, not a tree kill
        child.wait().unwrap();
        std::thread::sleep(Duration::from_secs(4));
        assert!(!marker.exists(), "bash outlived the wrapper");
    }
}
