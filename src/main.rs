//! jsh: pick a theme and apply it to whatever terminal you use.

mod picker;
mod render;
mod setup;
mod shell;
mod theme;

use shell::{Prompt, Shell};
use std::fs;
use std::io::{self, IsTerminal};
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

fn usage(themes: &[Theme]) -> String {
    let names: Vec<&str> = themes.iter().map(|t| t.name.as_str()).collect();
    format!(
        "Usage: jsh [--theme NAME] [--out DIR]
       jsh --setup | --uninstall [--out DIR] | --help

  --theme NAME  skip the picker
  --out DIR     write every file to DIR instead of your home folder; installs nothing
  --setup       only install the font
  --uninstall   remove the config and whatever jsh installed

Nothing uses the network.

Themes: {}",
        names.join(", ")
    )
}

#[derive(Default)]
struct Args {
    theme: Option<String>,
    out: Option<PathBuf>,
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
            // From when jsh downloaded packages; everything is offline now.
            "--offline" => {}
            "--setup" => parsed.setup = true,
            "--uninstall" | "-u" => parsed.uninstall = true,
            "--help" | "-h" => parsed.help = true,
            _ => return Err(format!("unknown option {arg}")),
        }
    }
    if parsed.setup && (parsed.uninstall || parsed.out.is_some() || parsed.theme.is_some()) {
        return Err("--setup can't be combined with other options".into());
    }
    Ok(parsed)
}

pub fn write(path: &Path, content: &str) -> Result<()> {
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

fn write_kitty(theme: &Theme, home: &Path) -> Result<()> {
    println!("==> Writing kitty config ({})", theme.name);
    write(
        &home.join(".config/kitty/kitty.conf"),
        &render::kitty_conf(theme),
    )?;
    write(
        &home.join(".config/kitty/current-theme.conf"),
        &render::kitty_theme(theme),
    )
}

fn write_iterm(theme: &Theme, home: &Path) -> Result<()> {
    let profile = home
        .join(ITERM_DIR)
        .join(format!("jsh-{}.json", theme.name));
    write(&profile, &render::iterm2_profile(theme))?;
    println!("==> Added the iTerm2 profile \"jsh — {}\"", theme.name);
    Ok(())
}

fn find_kitty(home: &Path) -> Option<PathBuf> {
    let app = PathBuf::from("/Applications/kitty.app/Contents/MacOS/kitty");
    setup::find_command("kitty", home).or_else(|| app.exists().then_some(app))
}

fn has_iterm(home: &Path) -> bool {
    let settings = home.join("Library/Application Support/iTerm2");
    cfg!(target_os = "macos")
        && (settings.exists() || Path::new("/Applications/iTerm.app").exists())
}

/// Write every file to a folder, whatever is installed on this machine.
fn generate(theme: &Theme, dir: &Path) -> Result<()> {
    write_kitty(theme, dir)?;
    write_iterm(theme, dir)?;
    write(
        &dir.join(".config/starship.toml"),
        &render::starship_toml(theme),
    )?;
    for shell in [Shell::Zsh, Shell::Bash] {
        shell::write_scripts(shell, theme, dir, &Prompt::BuiltIn)?;
    }
    println!("==> Generated ({}) in {}", theme.name, dir.display());
    Ok(())
}

fn apply(theme: &Theme, themes: &[Theme], home: &Path) -> Result<()> {
    setup::install(home);
    match Shell::detect() {
        Some(shell) => shell::install(shell, theme, home)?,
        None => {
            shell::write_scripts(Shell::Bash, theme, home, &Prompt::BuiltIn)?;
            println!("==> Your shell isn't zsh or bash, so its startup file wasn't changed.");
            println!("    To color each new window, run this from it: sh ~/.config/jsh/colors.sh");
        }
    }
    repair_iterm_profiles(themes, home)?;
    if has_iterm(home) {
        write_iterm(theme, home)?;
    }
    if let Some(kitty) = find_kitty(home) {
        write_kitty(theme, home)?;
        sync_kitty(&kitty, home);
    }
    if io::stdout().is_terminal() {
        print!("{}", render::preview(theme));
    }
    println!(
        "==> Applied ({}). Open a new window to see the prompt.",
        theme.name
    );
    println!("    For the font, choose Hack Nerd Font in your terminal's settings.");
    Ok(())
}

/// Recolor kitty windows that are already open.
fn sync_kitty(kitty: &Path, home: &Path) {
    let running = Command::new("pgrep")
        .args(["-x", "kitty"])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !running {
        return;
    }
    // kitty adds its process id to the socket name.
    let mut synced = false;
    for entry in fs::read_dir("/tmp").into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_ours = SOCKETS.iter().any(|s| name.starts_with(s))
            && entry.file_type().is_ok_and(|t| t.is_socket());
        if is_ours {
            synced |= Command::new(kitty)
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
pub fn remove_ours(path: &Path, marker: &str) -> Result<()> {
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
    shell::uninstall(home)?;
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
    if io::stdout().is_terminal() {
        print!("{}", render::PREVIEW_RESET);
    }
    println!("==> Uninstalled. If you ran `cargo install`, also run: cargo uninstall jsh");
    Ok(clean)
}

fn run() -> Result<ExitCode> {
    let themes = theme::all();
    let args = match parse_args(std::env::args().skip(1)) {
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
        return Ok(status(setup::install(&home)));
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
        if interactive {
            print!("{}", render::PREVIEW_RESET); // the picker's live preview
        }
        generate(theme, &home)?;
    } else {
        apply(theme, &themes, &home)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("jsh: {e}");
        ExitCode::FAILURE
    })
}
