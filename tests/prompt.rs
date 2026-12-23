//! Runs the generated prompt in real zsh and bash, against real git repos.

use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Shells found on this machine. macOS has bash 3.2 in /bin, often with a
/// newer one from Homebrew.
fn shells() -> Vec<(&'static str, &'static str)> {
    [
        ("zsh", "/bin/zsh"),
        ("zsh", "/usr/bin/zsh"),
        ("bash", "/bin/bash"),
        ("bash", "/opt/homebrew/bin/bash"),
        ("bash", "/usr/local/bin/bash"),
    ]
    .into_iter()
    .filter(|(_, path)| Path::new(path).exists())
    .collect()
}

fn home(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    let out = Command::new(env!("CARGO_BIN_EXE_jsh"))
        .args(["--theme", "jade", "--out"])
        .arg(&dir)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success());
    dir
}

unsafe extern "C" {
    fn setsid() -> i32;
}

/// Run a script in an interactive shell that has loaded the theme.
fn run(kind: &str, shell: &str, home: &Path, script: &str) -> String {
    // The same names for both shells: branch, marks, took.
    let show = if kind == "zsh" {
        r#"show() { _jsh_precmd; print -r -- "$psvar[1]|$psvar[2]|$psvar[3]"; }
           ago() { _jsh_start=$(( EPOCHREALTIME - $1 )); }
           setopt prompt_subst"#
    } else {
        r#"show() { _jsh_precmd; printf '%s\n' "$_jsh_branch|$_jsh_marks|$_jsh_took"; }
           ago() { _jsh_start=$(( SECONDS - $1 )); }"#
    };
    let flags: &[&str] = if kind == "zsh" {
        &["-f"]
    } else {
        &["--noprofile", "--norc"]
    };
    let mut command = Command::new(shell);
    // An interactive shell takes over the terminal it finds, which can close
    // the window running the tests. In its own session it has no terminal.
    // SAFETY: setsid is async-signal-safe.
    unsafe {
        command.pre_exec(|| match setsid() {
            -1 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        });
    }
    let out = command
        .args(flags)
        .args(["-i", "-c"])
        .arg(format!(
            ". \"$HOME/.config/jsh/init.{kind}\"\n{show}\n\
             git() {{ command git -c user.name=t -c user.email=t@example.com \"$@\"; }}\n{script}"
        ))
        .current_dir(home)
        .env("HOME", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CEILING_DIRECTORIES", home.parent().unwrap())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn shows_git_state() {
    for (i, (kind, shell)) in shells().into_iter().enumerate() {
        let home = home(&format!("git-{i}"));
        let out = run(
            kind,
            shell,
            &home,
            r#"show
git init -q -b main repo; cd repo; show
echo a > a; show
git add a; show
git commit -qm one; show
echo b > a; show
git commit -qam two
git clone -q . ../clone 2>/dev/null
cd ../clone; echo c > c; git add c; git commit -qm three; show
git -C ../repo commit -q --allow-empty -m four; git fetch -q; show
git checkout -q -b side HEAD~1; echo z > c; git add c; git commit -qm z
git merge main >/dev/null 2>&1; show
git merge --abort; git checkout -q --detach; show"#,
        );
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(
            lines[..9],
            [
                "||",
                "main||",
                "main|?|",
                "main|+|",
                "main||",
                "main|!|",
                "main|⇡1|",
                "main|⇡1⇣1|",
                "side|=|",
            ],
            "{shell}"
        );
        let commit = lines[9].strip_suffix("||").unwrap();
        assert!(commit.len() == 7 && commit.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}

#[test]
fn shows_the_time_slow_commands_took() {
    for (i, (kind, shell)) in shells().into_iter().enumerate() {
        let home = home(&format!("time-{i}"));
        let out = run(
            kind,
            shell,
            &home,
            "ago 1; show; ago 5; show; ago 3725; show; show",
        );
        assert_eq!(out, "||\n||5s\n||1h2m5s\n||\n", "{shell}");
    }
}

#[test]
fn a_branch_name_is_never_run_as_code() {
    for (i, (kind, shell)) in shells().into_iter().enumerate() {
        let home = home(&format!("branch-{i}"));
        // Bash 3.2 can't print an expanded prompt, so there only the variable
        // is checked.
        let print = if kind == "zsh" {
            r#"print -rP -- "$PROMPT""#
        } else {
            r#"if (( BASH_VERSINFO[0] >= 5 )); then eval 'printf "%s\n" "${PS1@P}"'; else show; fi"#
        };
        let out = run(
            kind,
            shell,
            &home,
            &format!("git init -q -b 'x$(touch${{IFS}}PWNED)%F`id`' . ; show; {print}"),
        );
        assert!(
            out.matches("x$(touch${IFS}PWNED)%F").count() >= 2,
            "{shell}: {out}"
        );
        assert!(!home.join("PWNED").exists(), "{shell}");
    }
}

#[test]
fn bash_keeps_other_prompt_commands_and_the_exit_status() {
    for (i, (_, shell)) in shells()
        .into_iter()
        .filter(|(k, _)| *k == "bash")
        .enumerate()
    {
        let home = home(&format!("bash-{i}"));
        let out = run(
            "bash",
            shell,
            &home,
            r#"PROMPT_COMMAND='echo "other $?"'
. ~/.config/jsh/init.bash; . ~/.config/jsh/init.bash
(exit 3); eval "$PROMPT_COMMAND"; printf '%q\n' "$_jsh_color"
true; eval "$PROMPT_COMMAND"; printf '%q\n' "$_jsh_color"; echo "$PROMPT_COMMAND""#,
        );
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!((lines[0], lines[2]), ("other 3", "other 0"), "{shell}");
        assert_ne!(lines[1], lines[3], "{shell}: same color for failure");
        assert_eq!(lines[4].matches("_jsh_precmd").count(), 1, "{shell}");
    }
}
