//! Theme support that works in any terminal: a small script that new shells
//! load to set the colors and the prompt.
//!
//! Everything lives in `~/.config/jsh`. The user's startup file only gets one
//! block that loads it, so switching themes never edits that file again.

use crate::render;
use crate::theme::{Color, Theme};
use crate::{Result, remove_ours, setup, write};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const DIR: &str = ".config/jsh";
const FILE_MARKER: &str = "written by jsh";
const RC_FILES: [&str; 5] = [
    ".zshrc",
    ".bashrc",
    ".bash_profile",
    ".bash_login",
    ".profile",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shell {
    Zsh,
    Bash,
}

impl Shell {
    /// The user's login shell, if it's one we support.
    pub fn detect() -> Option<Self> {
        let shell = std::env::var_os("SHELL")?;
        match Path::new(&shell).file_name()?.to_str()? {
            "zsh" => Some(Shell::Zsh),
            "bash" => Some(Shell::Bash),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Shell::Zsh => "zsh",
            Shell::Bash => "bash",
        }
    }

    fn prompt(self) -> &'static str {
        match self {
            Shell::Zsh => include_str!("shell/prompt.zsh"),
            Shell::Bash => include_str!("shell/prompt.bash"),
        }
    }

    /// The startup file for interactive shells. macOS terminals start bash as a
    /// login shell, which reads the first of these that exists.
    fn rc_file(self, home: &Path, macos: bool) -> PathBuf {
        match self {
            Shell::Zsh => home.join(".zshrc"),
            Shell::Bash if macos => [".bash_profile", ".bash_login", ".profile"]
                .into_iter()
                .map(|f| home.join(f))
                .find(|p| p.exists())
                .unwrap_or_else(|| home.join(".bash_profile")),
            Shell::Bash => home.join(".bashrc"),
        }
    }

    /// What goes in the startup file. ~/.profile can be read by other shells,
    /// so the bash block checks for bash.
    fn block(self) -> String {
        let check = match self {
            Shell::Zsh => "",
            Shell::Bash => "[ -n \"${BASH_VERSION-}\" ] && ",
        };
        let file = format!("\"$HOME/{DIR}/init.{}\"", self.name());
        format!("\n# jsh terminal theme\nif {check}[ -f {file} ]; then . {file}; fi\n")
    }
}

/// The prompt a new shell should start.
pub enum Prompt<'a> {
    BuiltIn,
    Starship(&'a Path),
    /// The user's startup file already starts Starship.
    None,
}

/// The closest of the theme's 16 colors. Using palette numbers in the prompt
/// works in every terminal, with or without 24-bit color.
fn nearest(theme: &Theme, color: &Color) -> usize {
    let distance = |c: &Color| -> i32 {
        c.rgb
            .iter()
            .zip(color.rgb)
            .map(|(a, b)| (i32::from(*a) - i32::from(b)).pow(2))
            .sum()
    };
    (0..16)
        .min_by_key(|&i| distance(&theme.ansi[i]))
        .unwrap_or(7)
}

fn colors_sh(theme: &Theme) -> String {
    // As a printf format: ESC is \033 and a backslash is \\.
    let escapes = render::preview(theme)
        .replace('\\', "\\\\")
        .replace('\x1b', "\\033");
    format!(
        r#"# {name} colors, {FILE_MARKER}
# To recolor a window that's already open: sh ~/{DIR}/colors.sh
if [ -t 1 ]; then
  case "${{TERM-}}:${{ITERM_PROFILE-}}" in
    :*|dumb:*|linux:*) ;;   # can't change colors
    *":jsh — "*) ;;         # the iTerm2 profile already has them
    *) printf '{escapes}' ;;
  esac
fi
"#,
        name = theme.name
    )
}

fn init_script(shell: Shell, theme: &Theme, prompt: &Prompt) -> String {
    let mut out = format!(
        "# {} theme for {}, {FILE_MARKER}
case $- in *i*) ;; *) return 0 ;; esac
. \"$HOME/{DIR}/colors.sh\"
",
        theme.name,
        shell.name()
    );
    match prompt {
        Prompt::None => {}
        Prompt::Starship(path) => {
            let path = path.display().to_string().replace('\'', r"'\''");
            out += &format!("eval \"$('{path}' init {})\"\n", shell.name());
        }
        Prompt::BuiltIn => {
            let s = &theme.starship;
            let mut text = shell.prompt().to_owned();
            for (key, color) in [
                ("@dir@", &s.dir),
                ("@ok@", &s.ok),
                ("@err@", &s.err),
                ("@branch@", &s.branch),
                ("@git@", &s.git),
                ("@duration@", &s.duration),
            ] {
                text = text.replace(key, &nearest(theme, color).to_string());
            }
            out.push('\n');
            out += &text;
        }
    }
    out
}

/// Write the scripts for one shell, without touching any startup file.
pub fn write_scripts(shell: Shell, theme: &Theme, home: &Path, prompt: &Prompt) -> Result<()> {
    let dir = home.join(DIR);
    write(&dir.join("colors.sh"), &colors_sh(theme))?;
    let init = dir.join(format!("init.{}", shell.name()));
    write(&init, &init_script(shell, theme, prompt))
}

/// Matches both `starship init zsh` and `'/full/path/starship' init zsh`.
fn starts_starship(line: &str) -> bool {
    !line.trim_start().starts_with('#')
        && (line.contains("starship init") || line.contains("starship' init"))
}

/// Drop the Starship lines that earlier versions added. A line the user wrote
/// stays.
fn without_old_hook(rc: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut lines = rc.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let is_hook = line.trim_end() == "# Starship prompt"
            && lines.peek().is_some_and(|l| starts_starship(l));
        if is_hook {
            lines.next();
            if kept.last().is_some_and(|l| l.trim().is_empty()) {
                kept.pop();
            }
        } else {
            kept.push(line);
        }
    }
    kept.concat()
}

/// Write the scripts and make new shells load them.
pub fn install(shell: Shell, theme: &Theme, home: &Path) -> Result<()> {
    let rc = shell.rc_file(home, cfg!(target_os = "macos"));
    let shown = rc.display();
    let content = match fs::read_to_string(&rc) {
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        other => other.map_err(|e| format!("{shown}: {e}"))?,
    };
    let cleaned = without_old_hook(&content);

    let starship = setup::find_command("starship", home);
    let prompt = match &starship {
        Some(_) if cleaned.lines().any(starts_starship) => Prompt::None,
        Some(path) => Prompt::Starship(path),
        None => Prompt::BuiltIn,
    };
    if starship.is_some() {
        println!("==> Writing Starship config ({})", theme.name);
        write(
            &home.join(".config/starship.toml"),
            &render::starship_toml(theme),
        )?;
    }
    write_scripts(shell, theme, home, &prompt)?;

    let block = shell.block();
    if cleaned != content {
        let block = if cleaned.contains(&block) { "" } else { &block };
        fs::write(&rc, format!("{cleaned}{block}")).map_err(|e| format!("{shown}: {e}"))?;
        println!("==> Replaced the old Starship lines in {shown}");
    } else if !content.contains(&block) {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&rc)
            .map_err(|e| format!("{shown}: {e}"))?;
        file.write_all(block.as_bytes())?;
        println!(
            "==> New {} shells load the theme from {shown}",
            shell.name()
        );
    }
    Ok(())
}

pub fn uninstall(home: &Path) -> Result<()> {
    for file in RC_FILES {
        let rc = home.join(file);
        let Ok(content) = fs::read_to_string(&rc) else {
            continue;
        };
        let cleaned = without_old_hook(&content)
            .replace(&Shell::Zsh.block(), "")
            .replace(&Shell::Bash.block(), "");
        if cleaned != content {
            fs::write(&rc, cleaned)?;
            println!("--> Removed the theme from ~/{file}");
        }
    }
    let dir = home.join(DIR);
    for file in ["colors.sh", "init.zsh", "init.bash"] {
        remove_ours(&dir.join(file), FILE_MARKER)?;
    }
    let _ = fs::remove_dir(&dir); // only succeeds when empty
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_our_old_hook() {
        let ours = "a=1\n\n# Starship prompt\neval \"$(starship init zsh)\"\nb=2\n";
        assert_eq!(without_old_hook(ours), "a=1\nb=2\n");
        let full_path = "a=1\n\n# Starship prompt\neval \"$('/x y/starship' init zsh)\"\n";
        assert_eq!(without_old_hook(full_path), "a=1\n");
        let theirs = "a=1\n\neval \"$(starship init zsh)\"\n# Starship prompt\n";
        assert_eq!(without_old_hook(theirs), theirs);
    }

    #[test]
    fn picks_the_file_bash_reads() {
        let home = std::env::temp_dir().join(format!("jsh-rc-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let rc = |macos| Shell::Bash.rc_file(&home, macos);
        assert_eq!(rc(false), home.join(".bashrc"));
        assert_eq!(rc(true), home.join(".bash_profile"));
        // A new ~/.bash_profile would stop bash from reading ~/.profile.
        fs::write(home.join(".profile"), "").unwrap();
        assert_eq!(rc(true), home.join(".profile"));
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn nearest_color_prefers_an_exact_match() {
        for theme in crate::theme::all() {
            for i in 0..16 {
                let found = nearest(&theme, &theme.ansi[i]);
                assert_eq!(theme.ansi[found].rgb, theme.ansi[i].rgb);
            }
        }
    }
}
