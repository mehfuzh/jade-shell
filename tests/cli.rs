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
        self.jsh_in("/bin/zsh", args)
    }

    fn jsh_in(&self, shell: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_jsh"))
            .args(args)
            .current_dir(&self.root)
            .env("HOME", self.root.join("home"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.root.join("bin").display()),
            )
            .env("ROOT", &self.root)
            .env("SHELL", shell)
            .env_remove("CARGO_HOME")
            .env_remove("CARGO_INSTALL_ROOT")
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

const BLOCK: &str = "# jsh terminal theme";

#[test]
fn themes_a_plain_terminal_without_network_and_uninstalls() {
    let s = Sandbox::new("plain");
    for tool in ["curl", "cargo", "brew"] {
        s.stub(tool, "touch \"$ROOT/network\"");
    }
    let rc = "alias x=y\n# starship init is only mentioned here\n";
    fs::write(s.home(".zshrc"), rc).unwrap();
    let log = ok(s.jsh(&[]));
    assert!(log.contains("Applied (osaka-jade)"), "{log}");
    ok(s.jsh(&["--theme", "dracula", "--offline"])); // the old flag still works

    assert_eq!(read(s.home(".zshrc")).matches(BLOCK).count(), 1);
    let init = read(s.home(".config/jsh/init.zsh"));
    assert!(init.starts_with("# dracula") && init.contains("PROMPT="));
    assert!(read(s.home(".config/jsh/colors.sh")).contains("#282a36"));
    assert!(!s.home(".config/starship.toml").exists());
    assert!(!s.root.join("network").exists());

    // Skipped if the machine has the font already.
    let installed_font = log.contains("Installing Hack Nerd Font");
    assert!(installed_font || log.contains("already installed"), "{log}");
    if installed_font {
        assert!(fs::metadata(s.home(FONT)).unwrap().len() > 1_000_000);
    }
    ok(s.jsh(&["--uninstall"]));
    assert!(!s.home(FONT).exists());
    assert!(!s.home(".config/jsh").exists());
    assert_eq!(read(s.home(".zshrc")), rc);
}

#[test]
fn bash_and_other_shells() {
    let s = Sandbox::new("shells");
    ok(s.jsh_in("/bin/bash", &["--theme", "jade"]));
    let rc = if cfg!(target_os = "macos") {
        ".bash_profile"
    } else {
        ".bashrc"
    };
    assert!(read(s.home(rc)).contains("init.bash"));
    assert!(!s.home(".zshrc").exists());
    ok(s.jsh(&["--uninstall"]));
    assert_eq!(read(s.home(rc)), "");

    let log = ok(s.jsh_in("/usr/bin/fish", &["--theme", "jade"]));
    assert!(log.contains("colors.sh"), "{log}");
    assert!(s.home(".config/jsh/colors.sh").exists());
    assert!(!s.home(".zshrc").exists());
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
    for file in ["init.zsh", "init.bash", "colors.sh"] {
        let script = read(s.root.join("my out/.config/jsh").join(file));
        assert!(!script.contains("@ok@") && !script.contains("@dir@"));
    }
    ok(s.jsh(&["--uninstall", "--out", "my out"]));
    assert!(!s.root.join("my out/.config/jsh").exists());
    assert!(!s.root.join("my out/.config/kitty").exists());
    assert_eq!(
        fs::read_dir(s.home("")).unwrap().count(),
        0,
        "HOME was changed"
    );
}

#[test]
fn uses_starship_when_it_is_there() {
    let s = Sandbox::new("starship");
    let init = s.home(".config/jsh/init.zsh");
    s.stub("starship", "exit 0");
    // The lines earlier versions added are replaced, not duplicated.
    fs::write(
        s.home(".zshrc"),
        "a=1\n\n# Starship prompt\neval \"$(starship init zsh)\"\nb=2\n",
    )
    .unwrap();
    ok(s.jsh(&["--theme", "jade"]));
    ok(s.jsh(&["--theme", "dracula"]));
    let rc = read(s.home(".zshrc"));
    assert!(rc.starts_with("a=1\nb=2\n"), "{rc}");
    assert!(!rc.contains("starship"), "{rc}");
    assert_eq!(rc.matches(BLOCK).count(), 1, "{rc}");
    assert!(read(&init).contains("starship' init zsh"));
    assert!(!read(&init).contains("PROMPT="));
    assert!(read(s.home(".config/starship.toml")).starts_with("# dracula"));

    // Removed later: the next run switches to the built-in prompt.
    fs::remove_file(s.root.join("bin/starship")).unwrap();
    ok(s.jsh(&["--theme", "dracula"]));
    assert!(read(&init).contains("PROMPT="));
    assert!(!read(&init).contains("starship"));
    assert_eq!(read(s.home(".zshrc")), rc);
}

#[test]
fn leaves_the_users_own_starship_line_alone() {
    let s = Sandbox::new("foreign");
    s.stub("starship", "exit 0");
    s.stub("cargo", "touch \"$ROOT/called\"");
    let rc = "eval \"$(starship init zsh)\"\n";
    fs::write(s.home(".zshrc"), rc).unwrap();
    ok(s.jsh(&["--theme", "jade"]));
    assert!(read(s.home(".zshrc")).starts_with(rc));
    let init = read(s.home(".config/jsh/init.zsh"));
    assert!(!init.contains("starship") && !init.contains("PROMPT="));
    ok(s.jsh(&["--uninstall"]));
    assert_eq!(read(s.home(".zshrc")), rc);
    assert!(s.root.join("bin/starship").exists());
    assert!(!s.root.join("called").exists());
}

#[test]
fn uninstall_undoes_earlier_versions_and_keeps_user_files() {
    let s = Sandbox::new("uninstall");
    s.stub("cargo", "echo \"cargo $*\" >> \"$ROOT/calls\"");
    s.stub("kitty", "exit 0");
    ok(s.jsh(&["--theme", "jade"]));
    assert!(s.home(".config/kitty/current-theme.conf").exists());

    // Starship installed by an earlier version, and files from before the rename.
    fs::create_dir_all(s.home(".local/share/jsh")).unwrap();
    let mut receipt = fs::read_to_string(s.home(".local/share/jsh/installed")).unwrap_or_default();
    receipt.push_str("cargo\tstarship\n");
    fs::write(s.home(".local/share/jsh/installed"), receipt).unwrap();
    let profiles = s.home("Library/Application Support/iTerm2/DynamicProfiles");
    fs::create_dir_all(&profiles).unwrap();
    fs::write(profiles.join("jade-shell-x.json"), "{}").unwrap();
    fs::create_dir_all(s.home(".local/share/jade/themes")).unwrap();
    fs::write(s.home(".config/kitty/kitty.conf"), "font_size 20\n").unwrap();

    ok(s.jsh(&["--uninstall"]));
    assert_eq!(read(s.root.join("calls")), "cargo uninstall starship\n");
    assert!(!s.home(".local/share/jsh").exists());
    assert!(!s.home(".local/share/jade").exists());
    assert!(!profiles.join("jade-shell-x.json").exists());
    assert!(!s.home(".config/kitty/current-theme.conf").exists());
    assert_eq!(read(s.home(".config/kitty/kitty.conf")), "font_size 20\n");
}

#[test]
fn rejects_bad_arguments() {
    let s = Sandbox::new("args");
    for args in [
        &["--theme"][..],
        &["--theme", "nope"],
        &["--out"],
        &["--theme", "dracula", "--out", "--offline"],
        &["--setup", "--theme", "jade"],
        &["--portable"],
    ] {
        assert!(!s.jsh(args).status.success(), "{args:?} was accepted");
    }
    assert_eq!(fs::read_dir(s.home("")).unwrap().count(), 0);
}

#[cfg(target_os = "macos")] // iTerm2 is macOS only
#[test]
fn applying_repairs_iterm2_profiles_without_a_guid() {
    let s = Sandbox::new("iterm2");
    let dir = s.home("Library/Application Support/iTerm2/DynamicProfiles");
    fs::create_dir_all(&dir).unwrap();
    for file in ["jade-shell-dracula.json", "jsh-dracula.json", "mine.json"] {
        fs::write(dir.join(file), "{}").unwrap();
    }
    ok(s.jsh(&["--theme", "jade"]));
    let first = read(dir.join("jsh-jade.json"));
    ok(s.jsh(&["--theme", "jade"]));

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
