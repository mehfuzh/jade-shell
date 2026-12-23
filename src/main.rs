//! jsh: pick a theme, install what it needs, write the terminal config.

mod picker;
mod render;
mod setup;
mod theme;

use std::fs;
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use theme::Theme;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const ITERM_DIR: &str = "Library/Application Support/iTerm2/DynamicProfiles";
/// Before the rename to jsh, files were named after jade-shell. Uninstall still
/// removes those, and kitty windows opened back then still get recolored.
const OLD_ITERM_PREFIX: &str = "jade-shell-";
const SOCKETS: [&str; 2] = ["jsh-kitty.sock", "jade-kitty.sock"];
const HOOK_MARKER: &str = "# Starship prompt";

fn usage(themes: &[Theme]) -> String {
    let names: Vec<&str> = themes.iter().map(|t| t.name.as_str()).collect();
    format!(
        "Usage: jsh [--theme NAME] [--offline | --out DIR]
       jsh --setup | --uninstall [--out DIR] | --help

  --theme NAME  skip the picker
  --offline     use no network: only the bundled font is installed (also JSH_OFFLINE=1)
  --out DIR     write the files to DIR instead of your home folder; installs nothing
  --setup       only install the font and packages
  --uninstall   remove the config and whatever jsh installed

Themes: {}",
        names.join(", ")
    )
}

#[derive(Default)]
struct Args {
    theme: Option<String>,
    out: Option<PathBuf>,
    offline: bool,
    setup: bool,
    uninstall: bool,
    help: bool,
}

fn parse_args(args: impl Iterator<Item = String>) -> std::result::Result<Args, String> {
    let mut parsed = Args::default();
    let mut args = args;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .filter(|v| !v.is_empty() && !v.starts_with('-'))
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "--theme" => parsed.theme = Some(value()?),
            "--out" => parsed.out = Some(value()?.into()),
            "--offline" => parsed.offline = true,
            "--setup" => parsed.setup = true,
            "--uninstall" | "-u" => parsed.uninstall = true,
            "--help" | "-h" => parsed.help = true,
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    if parsed.setup
        && (parsed.uninstall || parsed.offline || parsed.out.is_some() || parsed.theme.is_some())
    {
        return Err("--setup can't be combined with other options".into());
    }
    Ok(parsed)
}

fn write(path: &Path, content: &str) -> Result<()> {
    let result = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(path, content));
    result.map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Fix profiles from versions that left out the Guid, which iTerm2 can't load:
/// rewrite the ones for current themes, and delete those with the old name.
fn repair_iterm_profiles(themes: &[Theme], home: &Path) -> Result<()> {
    let dir = home.join(ITERM_DIR);
    for theme in themes {
        let path = dir.join(format!("jsh-{}.json", theme.name));
        if path.exists() {
            write(&path, &render::iterm2_profile(theme))?;
        }
    }
    for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(OLD_ITERM_PREFIX) && name.ends_with(".json") {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

fn write_config(theme: &Theme, home: &Path, with_starship: bool) -> Result<()> {
    println!("==> Writing kitty config ({})", theme.name);
    write(
        &home.join(".config/kitty/kitty.conf"),
        &render::kitty_conf(theme),
    )?;
    write(
        &home.join(".config/kitty/current-theme.conf"),
        &render::kitty_theme(theme),
    )?;

    let profile = home
        .join(ITERM_DIR)
        .join(format!("jsh-{}.json", theme.name));
    write(&profile, &render::iterm2_profile(theme))?;
    println!("==> Wrote iTerm2 dynamic profile: {}", profile.display());
    println!(
        "    In iTerm2, choose the profile \"jsh — {}\".",
        theme.name
    );

    if with_starship {
        println!("==> Writing Starship config ({})", theme.name);
        write(
            &home.join(".config/starship.toml"),
            &render::starship_toml(theme),
        )?;
    } else {
        println!("==> Starship not installed — skipping its config");
    }
    Ok(())
}

/// Matches both `starship init zsh` and `'/full/path/starship' init zsh`.
fn starts_starship(line: &str) -> bool {
    line.contains("starship init") || line.contains("starship' init")
}

/// Start Starship from ~/.zshrc, unless something there already does.
fn add_zsh_hook(home: &Path, starship: &Path) -> Result<()> {
    let rc = home.join(".zshrc");
    let current = fs::read(&rc).unwrap_or_default();
    if starts_starship(&String::from_utf8_lossy(&current)) {
        return Ok(());
    }
    let command = if setup::on_path("starship").is_some() {
        "starship".to_owned()
    } else {
        format!(
            "'{}'",
            starship.display().to_string().replace('\'', r"'\''")
        )
    };
    let mut file = fs::OpenOptions::new().create(true).append(true).open(&rc)?;
    write!(file, "\n{HOOK_MARKER}\neval \"$({command} init zsh)\"\n")?;
    println!("==> Starship hook added to ~/.zshrc");
    Ok(())
}

/// Drop the lines [`add_zsh_hook`] wrote. A hook the user wrote stays.
fn without_zsh_hook(rc: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut lines = rc.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let is_hook =
            line.trim_end() == HOOK_MARKER && lines.peek().is_some_and(|l| starts_starship(l));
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

/// Recolor kitty windows that are already open.
fn sync_kitty(home: &Path) {
    let running = Command::new("pgrep")
        .args(["-x", "kitty"])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let app = PathBuf::from("/Applications/kitty.app/Contents/MacOS/kitty");
    let kitty = setup::find_command("kitty", home).or_else(|| app.exists().then_some(app));
    let (true, Some(kitty)) = (running, kitty) else {
        println!("kitty isn't running — the theme applies on next launch.");
        return;
    };
    // kitty adds its process id to the socket name.
    let mut synced = false;
    for entry in fs::read_dir("/tmp").into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_ours = SOCKETS.iter().any(|s| name.starts_with(s))
            && entry.file_type().is_ok_and(|t| t.is_socket());
        if is_ours {
            synced |= Command::new(&kitty)
                .args(["@", "--to", &format!("unix:{}", entry.path().display())])
                .args(["set-colors", "--all", "--configured"])
                .arg(home.join(".config/kitty/current-theme.conf"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
        }
    }
    if synced {
        println!("Theme synced live to running kitty windows. ✨");
    } else {
        println!("kitty is running but remote control isn't active yet.");
        println!("Restart kitty once — after that, new themes apply live.");
    }
}

/// Delete a config file, but only if its first line shows jsh wrote it.
fn remove_ours(path: &Path, marker: &str) -> Result<()> {
    let Ok(content) = fs::read(path) else {
        return Ok(());
    };
    let content = String::from_utf8_lossy(&content);
    if content
        .lines()
        .next()
        .is_some_and(|l| l.starts_with("# ") && l.contains(marker))
    {
        fs::remove_file(path)?;
    } else {
        println!("    {} wasn't written by jsh — leaving it", path.display());
    }
    Ok(())
}

fn uninstall(home: &Path) -> Result<bool> {
    println!("==> Uninstalling jsh");
    let rc = home.join(".zshrc");
    if let Ok(content) = fs::read_to_string(&rc) {
        let cleaned = without_zsh_hook(&content);
        if cleaned != content {
            fs::write(&rc, cleaned)?;
            println!("--> Removed the Starship hook from ~/.zshrc");
        }
    }

    println!("--> Removing config files");
    let kitty = home.join(".config/kitty");
    remove_ours(&home.join(".config/starship.toml"), "Starship theme")?;
    remove_ours(&kitty.join("current-theme.conf"), "theme for kitty")?;
    remove_ours(&kitty.join("kitty.conf"), "kitty configuration — ")?;
    let _ = fs::remove_dir(&kitty); // only succeeds when empty
    for entry in fs::read_dir(home.join(ITERM_DIR))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name.starts_with("jsh-") || name.starts_with(OLD_ITERM_PREFIX);
        if ours && name.ends_with(".json") {
            fs::remove_file(entry.path())?;
        }
    }
    // The launcher that the old bash version's --install created.
    let launcher = home.join(".local/bin/jsh");
    if fs::read(&launcher).is_ok_and(|b| b.starts_with(b"#!/usr/bin/env bash")) {
        fs::remove_file(launcher)?;
    }

    let clean = setup::uninstall(home)?;
    println!("==> Uninstalled. If you ran `cargo install`, also run: cargo uninstall jsh");
    Ok(clean)
}

fn run() -> Result<ExitCode> {
    let themes = theme::all();
    let mut args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("{e}\n{}", usage(&themes));
            return Ok(ExitCode::FAILURE);
        }
    };
    if args.help {
        println!("{}", usage(&themes));
        return Ok(ExitCode::SUCCESS);
    }
    args.offline |= std::env::var("JSH_OFFLINE").is_ok_and(|v| v == "1");

    let status = |ok| {
        if ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    };
    let home = match &args.out {
        Some(dir) => {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            dir.canonicalize()?
        }
        None => std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from)
            .ok_or("HOME is not set")?,
    };
    if args.uninstall {
        return Ok(status(uninstall(&home)?));
    }
    if args.setup {
        return Ok(status(setup::install(&home, false)));
    }

    let interactive = io::stdin().is_terminal() && io::stdout().is_terminal();
    let theme = if args.theme.is_none() && interactive {
        match picker::pick(&themes, theme::DEFAULT)? {
            Some(theme) => theme,
            None => {
                println!("Cancelled — nothing changed.");
                return Ok(ExitCode::SUCCESS);
            }
        }
    } else {
        let name = args.theme.as_deref().unwrap_or(theme::DEFAULT);
        let Some(theme) = themes.iter().find(|t| t.name == name) else {
            eprintln!("unknown theme {name}\n{}", usage(&themes));
            return Ok(ExitCode::FAILURE);
        };
        theme
    };
    picker::welcome(themes.len());

    if args.out.is_some() {
        write_config(theme, &home, true)?;
        println!("==> Generated ({}) in {}", theme.name, home.display());
        return Ok(ExitCode::SUCCESS);
    }

    setup::install(&home, args.offline);
    repair_iterm_profiles(&themes, &home)?;
    let starship = setup::find_command("starship", &home);
    write_config(theme, &home, starship.is_some())?;
    if let Some(starship) = &starship {
        add_zsh_hook(&home, starship)?;
    }
    sync_kitty(&home);
    println!("==> Applied ({})", theme.name);
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("jsh: {e}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_our_zsh_hook() {
        let ours = "a=1\n\n# Starship prompt\neval \"$(starship init zsh)\"\nb=2\n";
        assert_eq!(without_zsh_hook(ours), "a=1\nb=2\n");
        let full_path = "a=1\n\n# Starship prompt\neval \"$('/x y/starship' init zsh)\"\n";
        assert_eq!(without_zsh_hook(full_path), "a=1\n");
        let theirs = "a=1\n\neval \"$(starship init zsh)\"\n# Starship prompt\n";
        assert_eq!(without_zsh_hook(theirs), theirs);
    }
}
