//! Reading bash's command line the way bash does, and mapping exit statuses back to bash's range.

use std::ffi::OsString;

/// The position of the command string: `-c` (alone or in a cluster like `-lc`) only sets a flag, and the command is
/// the first argument after the options. Claude Code calls `bash -c -l "<command>"`. None when there is no `-c`.
pub fn command_index(arguments: &[OsString]) -> Option<usize> {
    let mut saw_c = false;
    let mut index = 0;
    while index < arguments.len() {
        let text = arguments[index].to_string_lossy();
        if text == "--" || text == "-" {
            index += 1;
            break;
        }
        if text.starts_with("--") {
            if matches!(text.as_ref(), "--rcfile" | "--init-file") {
                index += 1; // the option's value
            }
        } else if text.len() > 1 && (text.starts_with('-') || text.starts_with('+')) {
            let flags = &text[1..];
            saw_c |= flags.contains('c');
            if flags.ends_with('o') || flags.ends_with('O') {
                index += 1; // -o name, -O shopt_name
            }
        } else {
            break;
        }
        index += 1;
    }
    (saw_c && index < arguments.len()).then_some(index)
}

/// Bash's own codes are 0 to 255. Anything else is a Windows status from a killed process (0xC000013A and the like),
/// which would truncate to a meaningless byte, possibly 0: report it as a plain failure.
pub fn exit_code(code: Option<i32>) -> u8 {
    code.and_then(|code| u8::try_from(code).ok()).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(arguments: &[&str]) -> Option<usize> {
        command_index(&arguments.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn finds_the_command_where_bash_does() {
        assert_eq!(index(&["-c", "echo"]), Some(1));
        assert_eq!(index(&["-c", "-l", "echo"]), Some(2)); // how Claude Code calls it
        assert_eq!(index(&["-lc", "echo", "name"]), Some(1));
        assert_eq!(index(&["-o", "errexit", "-c", "echo"]), Some(3));
        assert_eq!(index(&["--login", "-c", "echo"]), Some(2));
        assert_eq!(index(&["-c", "--", "echo"]), Some(2));
    }

    #[test]
    fn leaves_other_calls_alone() {
        assert_eq!(index(&["script.sh", "-c"]), None);
        assert_eq!(index(&["--version"]), None);
        assert_eq!(index(&["-l"]), None);
        assert_eq!(index(&["-c"]), None);
    }

    #[test]
    fn exit_codes() {
        assert_eq!(exit_code(Some(0)), 0);
        assert_eq!(exit_code(Some(255)), 255);
        assert_eq!(exit_code(Some(0xC000013Au32 as i32)), 1);
        assert_eq!(exit_code(Some(256)), 1);
        assert_eq!(exit_code(None), 1);
    }
}
