//! Runs the real binary. Every test has its own throwaway HOME, and PATH only
//! holds stubs and system tools, so nothing real is installed or recolored.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const FONT: &str = if cfg!(target_os = "macos") {
    "Library/Fonts/HackNerdFont-Regular.ttf"
} else {
    ".local/share/fonts/HackNerdFont-Regular.ttf"
};

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("home")).unwrap();
        fs::create_dir_all(root.join("bin")).unwrap();
        let sandbox = Sandbox { root };
        sandbox.stub("pgrep", "exit 1"); // "kitty isn't running"
        sandbox
    }

    fn stub(&self, name: &str, body: &str) {
        let path = self.root.join("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn home(&self, path: &str) -> PathBuf {
        self.root.join("home").join(path)
    }

    fn jsh(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_jsh"))
            .args(args)
            .current_dir(&self.root)
            .env("HOME", self.root.join("home"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.root.join("bin").display()),
            )
            .env("ROOT", &self.root)
            .env_remove("CARGO_HOME")
            .env_remove("CARGO_INSTALL_ROOT")
            .env_remove("JSH_OFFLINE")
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

#[track_caller]
fn ok(out: Output) -> String {
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    text
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path.as_ref()).unwrap_or_else(|e| panic!("{}: {e}", path.as_ref().display()))
}

#[test]
fn offline_applies_without_installing() {
    let s = Sandbox::new("offline");
    for tool in ["curl", "cargo", "brew"] {
        s.stub(tool, "touch \"$ROOT/network\"");
    }
    let log = ok(s.jsh(&["--offline"]));
    assert!(log.contains("Applied (osaka-jade)"), "{log}");
    assert!(log.contains("Starship not installed"), "{log}");
    assert!(read(s.home(".config/kitty/current-theme.conf")).contains("#111c18"));
    assert!(!s.home(".config/starship.toml").exists());
    assert!(!s.home(".zshrc").exists());
    assert!(!s.root.join("network").exists());
    // The bundled font needs no network. Skipped if the machine has it already.
    if log.contains("Installing Hack Nerd Font") {
        let font = s.home(FONT);
        assert!(fs::metadata(&font).unwrap().len() > 1_000_000);
        ok(s.jsh(&["--uninstall"]));
        assert!(!font.exists());
    } else {
        assert!(log.contains("already installed"), "{log}");
    }
}

#[test]
fn out_writes_every_theme_and_leaves_home_alone() {
    let s = Sandbox::new("out");
    let help = ok(s.jsh(&["--help"]));
    let names = help.split("Themes: ").nth(1).unwrap().trim();
    for name in names.split(", ") {
        ok(s.jsh(&["--out", "my out", "--theme", name]));
        let kitty = read(s.root.join("my out/.config/kitty/current-theme.conf"));
        assert!(kitty.starts_with(&format!("# {name} theme for kitty\n")));
        assert_eq!(kitty.lines().filter(|l| l.starts_with("color")).count(), 16);
        let starship: toml::Table =
            toml::from_str(&read(s.root.join("my out/.config/starship.toml"))).unwrap();
        assert!(starship.contains_key("format"));
        let profile = s.root.join(format!(
            "my out/Library/Application Support/iTerm2/DynamicProfiles/jsh-{name}.json"
        ));
        let json: serde_json::Value = serde_json::from_str(&read(profile)).unwrap();
        // Without a Guid, iTerm2 ignores the profile.
        assert_eq!(json["Profiles"][0]["Guid"], format!("jsh-{name}"));
        for i in 0..16 {
            assert!(json["Profiles"][0][format!("Ansi {i} Color")].is_object());
        }
    }
    ok(s.jsh(&["--uninstall", "--out", "my out"]));
    assert!(!s.root.join("my out/.config/kitty").exists());
    assert_eq!(
        fs::read_dir(s.home("")).unwrap().count(),
        0,
        "HOME was changed"
    );
}

#[test]
fn installs_starship_hooks_it_and_uninstalls() {
    let s = Sandbox::new("install");
    fs::write(s.home(".zshrc"), "alias x=y\n").unwrap();
    s.stub("brew", "echo \"brew $*\" >> \"$ROOT/calls\"");
    s.stub(
        "cargo",
        r#"echo "cargo $*" >> "$ROOT/calls"
if [ "$1" = install ]; then
  mkdir -p "$HOME/.cargo/bin"; cp "$0" "$HOME/.cargo/bin/starship"
else rm "$HOME/.cargo/bin/starship"; fi"#,
    );
    ok(s.jsh(&["--theme", "jade"]));
    ok(s.jsh(&["--theme", "dracula"])); // already installed, hook already there
    let calls = read(s.root.join("calls"));
    assert_eq!(
        calls.matches("cargo install --locked --version").count(),
        1,
        "{calls}"
    );
    assert!(read(s.home(".config/starship.toml")).starts_with("# dracula"));
    let rc = read(s.home(".zshrc"));
    assert_eq!(rc.matches("init zsh").count(), 1, "{rc}");
    assert!(
        rc.contains(".cargo/bin/starship' init zsh"),
        "not on PATH, needs full path: {rc}"
    );

    // Files from before the rename to jsh.
    let old_profile =
        s.home("Library/Application Support/iTerm2/DynamicProfiles/jade-shell-x.json");
    fs::write(&old_profile, "{}").unwrap();
    fs::create_dir_all(s.home(".local/share/jade/themes")).unwrap();

    fs::write(s.home(".config/kitty/kitty.conf"), "font_size 20\n").unwrap();
    ok(s.jsh(&["--uninstall"]));
    assert!(read(s.root.join("calls")).contains("cargo uninstall starship"));
    assert_eq!(read(s.home(".zshrc")), "alias x=y\n");
    assert!(!s.home(".config/starship.toml").exists());
    assert!(!s.home(".local/share/jsh").exists());
    assert!(!s.home(".local/share/jade").exists());
    assert!(!old_profile.exists());
    assert_eq!(read(s.home(".config/kitty/kitty.conf")), "font_size 20\n");
}

#[test]
fn uninstall_leaves_a_starship_it_did_not_install() {
    let s = Sandbox::new("foreign");
    s.stub("starship", "exit 0");
    s.stub("cargo", "touch \"$ROOT/called\"");
    ok(s.jsh(&["--theme", "jade", "--offline"]));
    assert!(read(s.home(".zshrc")).contains("$(starship init zsh)"));
    ok(s.jsh(&["--uninstall"]));
    assert!(s.root.join("bin/starship").exists());
    assert!(!s.root.join("called").exists());
}

#[test]
fn rejects_bad_arguments() {
    let s = Sandbox::new("args");
    for args in [
        &["--theme"][..],
        &["--theme", "nope"],
        &["--out"],
        &["--theme", "dracula", "--out", "--offline"],
        &["--setup", "--offline"],
        &["--portable"],
    ] {
        assert!(!s.jsh(args).status.success(), "{args:?} was accepted");
    }
    assert_eq!(fs::read_dir(s.home("")).unwrap().count(), 0);
}

#[test]
fn applying_repairs_iterm2_profiles_without_a_guid() {
    let s = Sandbox::new("iterm2");
    let dir = s.home("Library/Application Support/iTerm2/DynamicProfiles");
    fs::create_dir_all(&dir).unwrap();
    for file in ["jade-shell-dracula.json", "jsh-dracula.json", "mine.json"] {
        fs::write(dir.join(file), "{}").unwrap();
    }
    ok(s.jsh(&["--offline", "--theme", "jade"]));
    let first = read(dir.join("jsh-jade.json"));
    ok(s.jsh(&["--offline", "--theme", "jade"]));

    let mut files: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, ["jsh-dracula.json", "jsh-jade.json", "mine.json"]);
    assert!(read(dir.join("jsh-dracula.json")).contains(r#""Guid" : "jsh-dracula""#));
    assert_eq!(
        read(dir.join("jsh-jade.json")),
        first,
        "changed on the second run"
    );
    assert_eq!(read(dir.join("mine.json")), "{}");
}
