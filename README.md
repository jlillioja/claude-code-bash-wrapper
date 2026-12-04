# claude-code-bash-wrapper

On Windows, Claude Code's Bash tool changes some commands before Git Bash runs them. This is a drop-in `bash.exe` that
delivers them unchanged. Unofficial; not affiliated with Anthropic.

What it fixes:

- **Every `\\` becomes `\`**, even inside single quotes or a quoted heredoc (`<<'EOF'`). `x = 'a\\'` reaches Python as
  `x = 'a\'`, and `"\\n"` in an edit script is written to the file as a real newline.
  ([anthropics/claude-code#110308](https://github.com/anthropics/claude-code/issues/110308),
  [#112033](https://github.com/anthropics/claude-code/issues/112033))
- **Commands over 8,186 characters are cut off**, usually reported as
  `unexpected EOF while looking for matching '`.
  ([#97692](https://github.com/anthropics/claude-code/issues/97692),
  [#102533](https://github.com/anthropics/claude-code/issues/102533),
  [#112905](https://github.com/anthropics/claude-code/issues/112905),
  [#85111](https://github.com/anthropics/claude-code/issues/85111))

## Install

Needs Git for Windows, which Claude Code's Bash tool already uses. In PowerShell:

```powershell
irm https://raw.githubusercontent.com/jlillioja/claude-code-bash-wrapper/main/install.ps1 | iex
```

Then restart Claude Code from a new terminal. To check that it works, ask Claude to run
`printf '%s' 'a\\b' | od -c`: it should print `a \ \ b`.

The installer downloads the release for your machine (x64 or ARM64), checks its SHA-256, installs it to
`%LOCALAPPDATA%\Programs\claude-code-bash-wrapper\bash.exe`, and sets the user environment variable
`CLAUDE_CODE_GIT_BASH_PATH` to it. If your `~/.claude/settings.json` sets that variable in its `env` block, that
value wins, and the installer warns you. Rerun the same line to update; it works while Claude Code is running.

To uninstall:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/jlillioja/claude-code-bash-wrapper/main/install.ps1))) -Uninstall
```

If the wrapper is missing, Claude Code logs a warning and falls back to its own Git Bash detection, so a broken install
leaves the Bash tool working as before.

## How it works

Git Bash's runtime (MSYS) rebuilds argv from the Windows command line, and treats `\\` as an escape and long arguments
as truncatable. Claude Code passes each command as one `bash -c "<command>"` argument, so bash never sees the original
text.

The wrapper is a native Windows program, so it reads its arguments with the standard Windows rules, which keep
backslashes and accept the full 32K command line. It writes the command to a temp file and runs Git Bash on
`. 'C:/…/cmd.sh'`: a short command line with no backslashes left to lose. Every other argument passes through.

Details that matter:

- It finds the command the way bash does: the first argument after the options. Claude Code calls
  `bash -c -l "<command>"`.
- When it has no console window (Claude Code starts it hidden), it starts bash with `CREATE_NO_WINDOW`. Without that,
  every command flashes a console window in front of your work.
- Bash runs in a kill-on-close job object, so stopping the wrapper also stops bash and its children.
- Windows status codes from killed processes come back as exit code 1, not a truncated byte.
- It finds Git Bash through `BASH_WRAPPER_REAL_BASH` if set, then Git for Windows' registry entry, the Git that
  `git.exe` on PATH belongs to, and the usual install folders. It never runs itself.

## Build from source

```powershell
cargo test --release
.\install.ps1 -FromFile target\release\bash.exe
```

`tests\install.Tests.ps1` tests the installer without touching your environment.

## License

MIT
