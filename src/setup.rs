//! Installs the font and packages listed in Cargo.toml under
//! `[package.metadata.jsh]`, and removes them again on uninstall.

use crate::Result;
use serde::Deserialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Deserialize)]
struct CargoToml {
    package: Package,
}

#[derive(Deserialize)]
struct Package {
    metadata: Metadata,
}

#[derive(Deserialize)]
struct Metadata {
    jsh: Config,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    font: Font,
    packages: Vec<Tool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct Font {
    name: String,
    file_prefix: String,
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct Tool {
    command: String,
    cargo: Option<String>,
    version: Option<String>,
    brew_cask: Option<String>,
    macos_app: Option<PathBuf>,
    homepage: Option<String>,
}

/// The font release archive, so installing it needs no network.
const FONT_ARCHIVE: &[u8] = include_bytes!("../assets/fonts/Hack.tar.xz");

fn config() -> Config {
    let manifest: CargoToml = toml::from_str(include_str!("../Cargo.toml"))
        .unwrap_or_else(|e| panic!("Cargo.toml [package.metadata.jsh]: {e}"));
    manifest.package.metadata.jsh
}

/// Where `cargo install` puts binaries.
fn cargo_bin(home: &Path) -> PathBuf {
    let dir = |var| {
        std::env::var_os(var)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    dir("CARGO_INSTALL_ROOT")
        .or_else(|| dir("CARGO_HOME"))
        .unwrap_or_else(|| home.join(".cargo"))
        .join("bin")
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Find a command on PATH only.
pub fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| is_executable(p))
}

/// Find a command on PATH, or where jsh and cargo put binaries.
pub fn find_command(name: &str, home: &Path) -> Option<PathBuf> {
    on_path(name).or_else(|| {
        [home.join(".local/bin"), cargo_bin(home)]
            .into_iter()
            .map(|d| d.join(name))
            .find(|p| is_executable(p))
    })
}

/// Run a command with its output visible; an error if it fails.
fn run(cmd: &mut Command) -> Result<()> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let status = cmd
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("{name}: {e}"))?;
    if !status.success() {
        return Err(format!("{name} failed ({status})").into());
    }
    Ok(())
}

// ---------- Receipt: what jsh installed, so uninstall removes only that ----------

fn receipt_path(home: &Path) -> PathBuf {
    home.join(".local/share/jsh/installed")
}

fn record(home: &Path, kind: &str, value: &str) -> Result<()> {
    let path = receipt_path(home);
    fs::create_dir_all(path.parent().unwrap())?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{kind}\t{value}")?;
    Ok(())
}

// ---------- Install ----------

fn font_dirs(home: &Path) -> Vec<PathBuf> {
    // The first one is where jsh installs.
    if cfg!(target_os = "macos") {
        vec![home.join("Library/Fonts"), "/Library/Fonts".into()]
    } else {
        vec![
            home.join(".local/share/fonts"),
            home.join(".fonts"),
            "/usr/local/share/fonts".into(),
            "/usr/share/fonts".into(),
        ]
    }
}

fn has_font(dir: &Path, prefix: &str) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| match e.file_type() {
        Ok(t) if t.is_dir() => has_font(&e.path(), prefix),
        _ => e.file_name().to_string_lossy().starts_with(prefix),
    })
}

/// Deletes the unpacking folder on every exit path.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self> {
        let path = std::env::temp_dir().join(format!("jsh-{}", std::process::id()));
        fs::create_dir(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(TempDir(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn install_font(font: &Font, home: &Path) -> Result<()> {
    let dirs = font_dirs(home);
    if dirs.iter().any(|d| has_font(d, &font.file_prefix)) {
        println!("--> {} is already installed", font.name);
        return Ok(());
    }
    println!("--> Installing {} {}", font.name, font.version);
    let tmp = TempDir::new()?;
    let archive = tmp.0.join("font.tar.xz");
    fs::write(&archive, FONT_ARCHIVE)?;
    let unpacked = tmp.0.join("unpacked");
    fs::create_dir(&unpacked)?;
    run(Command::new("tar")
        .arg("-xJf")
        .arg(&archive)
        .arg("-C")
        .arg(&unpacked))?;

    let target = &dirs[0];
    fs::create_dir_all(target)?;
    let mut count = 0;
    for entry in fs::read_dir(&unpacked)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&font.file_prefix) && name.ends_with(".ttf") {
            let dest = target.join(&name);
            fs::copy(entry.path(), &dest)?;
            record(home, "font", &dest.to_string_lossy())?;
            count += 1;
        }
    }
    if count == 0 {
        return Err(format!("no {}*.ttf files in the bundled archive", font.file_prefix).into());
    }
    if on_path("fc-cache").is_some() {
        let _ = run(Command::new("fc-cache").arg("-f").arg(target));
    }
    println!("    {count} font files in {}", target.display());
    Ok(())
}

fn install_tool(tool: &Tool, home: &Path) -> Result<()> {
    let name = &tool.command;
    if find_command(name, home).is_some() || tool.macos_app.as_deref().is_some_and(is_executable) {
        println!("--> {name} is already installed");
        return Ok(());
    }
    if let (Some(krate), Some(version)) = (&tool.cargo, &tool.version) {
        println!("--> Installing {name} {version} with cargo (compiles it, takes a few minutes)");
        // Run from home so this repo's own cargo config doesn't apply.
        run(Command::new("cargo")
            .args(["install", "--locked", "--version", version, krate])
            .current_dir(home))?;
        return record(home, "cargo", krate);
    }
    if let Some(cask) = &tool.brew_cask
        && cfg!(target_os = "macos")
        && on_path("brew").is_some()
    {
        println!("--> Installing {name} with Homebrew");
        run(Command::new("brew").args(["install", "--cask", cask]))?;
        return record(home, "brew-cask", cask);
    }
    let hint = tool
        .homepage
        .as_deref()
        .map(|h| format!(": {h}"))
        .unwrap_or_default();
    Err(format!("install {name} yourself{hint}").into())
}

/// Install whatever is missing: the bundled font, and unless `offline`, the
/// packages. A failure doesn't stop the rest; returns false if one failed.
pub fn install(home: &Path, offline: bool) -> bool {
    let config = config();
    println!("==> Checking the font and packages");
    let mut ok = true;
    let mut check = |name: &str, result: Result<()>| {
        if let Err(e) = result {
            eprintln!("    {name} not installed — {e}");
            ok = false;
        }
    };
    check(&config.font.name, install_font(&config.font, home));
    for tool in config.packages.iter().filter(|_| !offline) {
        check(&tool.command, install_tool(tool, home));
    }
    ok
}

// ---------- Uninstall ----------

/// Undo [`install`]. Returns false if something recorded could not be removed.
pub fn uninstall(home: &Path) -> Result<bool> {
    let path = receipt_path(home);
    let receipt = fs::read_to_string(&path).unwrap_or_default();
    let mut left = String::new();
    let mut fonts = 0;
    for line in receipt.lines() {
        let Some((kind, value)) = line.split_once('\t') else {
            continue;
        };
        let result = match kind {
            "font" => {
                fonts += 1;
                match fs::remove_file(value) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                    _ => Ok(()),
                }
            }
            "cargo" => {
                println!("--> Removing {value}");
                run(Command::new("cargo")
                    .args(["uninstall", value])
                    .current_dir(home))
            }
            // You may be running this inside kitty, so leave apps alone.
            "brew-cask" => {
                println!("--> Leaving {value}; remove it with: brew uninstall --cask {value}");
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            eprintln!("    could not remove {value}: {e}");
            left.push_str(line);
            left.push('\n');
        }
    }
    if fonts > 0 {
        println!("--> Removed the fonts jsh installed");
    }
    // The bash version, jade-shell, kept copies of the theme manifests here.
    let _ = fs::remove_dir_all(home.join(".local/share/jade"));
    let share = path.parent().unwrap();
    if share.exists() {
        fs::remove_dir_all(share)?;
    }
    if !left.is_empty() {
        fs::create_dir_all(share)?;
        fs::write(&path, &left)?;
    }
    Ok(left.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_toml_lists_usable_packages() {
        let c = config();
        for t in &c.packages {
            assert_eq!(
                t.cargo.is_some(),
                t.version.is_some(),
                "{}: cargo needs a version",
                t.command
            );
            assert!(
                t.cargo.is_some() || t.brew_cask.is_some(),
                "{}: no installer",
                t.command
            );
        }
    }
}
