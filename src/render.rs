//! Turns a theme into config file contents. Nothing here touches the disk.

use crate::theme::{Color, Theme};
use std::fmt::Write;

pub fn kitty_conf(theme: &Theme) -> String {
    format!(
        r#"# kitty configuration — {name}
font_family      Hack Nerd Font
bold_font         auto
italic_font       auto
bold_italic_font  auto
font_size         13.0

window_padding_width    12
cursor_shape            beam
cursor_beam_unfocused   hollow
scrollback_lines        10000
enable_audio_bell       no
copy_on_select          yes
confirm_os_window_close 0
# Keep the native macOS titlebar so the window has a proper drag handle
hide_window_decorations no
macos_titlebar_color    background
macos_show_window_title_in window

# Let jsh live-sync theme colors into running kitty windows
allow_remote_control    yes
listen_on               unix:/tmp/jsh-kitty.sock

include current-theme.conf
"#,
        name = theme.name
    )
}

pub fn kitty_theme(t: &Theme) -> String {
    let mut out = format!(
        "# {} theme for kitty
foreground           {}
background           {}
selection_foreground {}
selection_background {}
cursor               {}
url_color            {}

",
        t.name,
        t.foreground,
        t.background,
        t.selection_foreground,
        t.selection_background,
        t.cursor,
        t.url,
    );
    for i in 0..8 {
        for n in [i, i + 8] {
            let _ = writeln!(out, "{:<7} {}", format!("color{n}"), t.ansi[n]);
        }
    }
    out
}

pub fn starship_toml(t: &Theme) -> String {
    let rgb = |c: &Color| format!("{},{},{}", c.rgb[0], c.rgb[1], c.rgb[2]);
    let s = &t.starship;
    format!(
        r#"# {name} Starship theme
format = """
$directory$git_branch$git_status$nodejs$python$rust$golang$cmd_duration
$character"""

[character]
success_symbol = "[❯](bold {ok})"
error_symbol   = "[❯](bold {err})"

[directory]
style = "bold {dir}"
read_only = " 🔒"
truncation_length = 3

[git_branch]
symbol = "🌱 "
style = "bold {branch}"

[git_status]
style = "bold {git}"

[nodejs]
symbol = "⬢ "
style = "{ok}"

[python]
symbol = "🐍 "
style = "bold {git}"

[rust]
symbol = "🦀 "
style = "bold {duration}"

[golang]
symbol = "🐹 "
style = "bold {dir}"

[cmd_duration]
min_time = 2000
format = "took [$duration](bold {duration}) "

[line_break]
disabled = true
"#,
        name = t.name,
        ok = rgb(&s.ok),
        err = rgb(&s.err),
        dir = rgb(&s.dir),
        branch = rgb(&s.branch),
        git = rgb(&s.git),
        duration = rgb(&s.duration),
    )
}

/// An iTerm2 "dynamic profile"; color components are 0-1 floats. iTerm2 skips
/// profiles without a Guid. It must stay the same for a theme, or each run
/// would add another profile.
pub fn iterm2_profile(t: &Theme) -> String {
    let mut colors = vec![
        ("Cursor Color".to_owned(), &t.cursor),
        ("Cursor Text Color".to_owned(), &t.background),
        ("Background Color".to_owned(), &t.background),
        ("Foreground Color".to_owned(), &t.foreground),
        ("Link Color".to_owned(), &t.url),
        ("Selected Text Color".to_owned(), &t.selection_foreground),
        ("Selection Color".to_owned(), &t.selection_background),
    ];
    colors.extend(
        t.ansi
            .iter()
            .enumerate()
            .map(|(i, c)| (format!("Ansi {i} Color"), c)),
    );

    let lines: Vec<String> = colors
        .iter()
        .map(|(key, c)| {
            let [r, g, b] = c.rgb.map(|v| f64::from(v) / 255.0);
            format!(
                r#"    "{key}" : {{ "Color Space" : "sRGB", "Red Component" : {r:.4}, "Green Component" : {g:.4}, "Blue Component" : {b:.4} }}"#
            )
        })
        .collect();
    format!(
        "{{\n  \"Profiles\" : [ {{\n    \"Name\" : \"jsh — {0}\",\n    \"Guid\" : \"jsh-{0}\",\n{1}\n  }} ]\n}}\n",
        t.name,
        lines.join(",\n")
    )
}

/// OSC escapes that recolor the terminal: 10/11/12 are foreground,
/// background and cursor, 4 sets colors 0-15.
pub fn preview(t: &Theme) -> String {
    let mut out = format!(
        "\x1b]10;{}\x1b\\\x1b]11;{}\x1b\\\x1b]12;{}\x1b\\",
        t.foreground, t.background, t.cursor
    );
    for (i, c) in t.ansi.iter().enumerate() {
        let _ = write!(out, "\x1b]4;{i};{c}\x1b\\");
    }
    out
}

/// Undoes [`preview`]: back to the terminal's configured colors.
pub const PREVIEW_RESET: &str = "\x1b]104\x1b\\\x1b]110\x1b\\\x1b]111\x1b\\\x1b]112\x1b\\";
