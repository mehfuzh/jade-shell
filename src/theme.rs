//! Theme manifests (`themes/<name>.json`), compiled into the binary.

use serde::Deserialize;

macro_rules! manifests {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../themes/", $name, ".json")))),*]
    };
}

/// Every theme, in picker order.
const MANIFESTS: &[(&str, &str)] = manifests![
    "github-dark",
    "dracula",
    "gruvbox-dark",
    "tokyo-night",
    "catppuccin-latte",
    "catppuccin-frappe",
    "catppuccin-macchiato",
    "catppuccin-mocha",
    "osaka",
    "jade",
    "osaka-jade",
    "retropc",
];

pub const DEFAULT: &str = "osaka-jade";

/// A `#rrggbb` color. Keeps the original text so output matches the manifest.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "String")]
pub struct Color {
    pub hex: String,
    pub rgb: [u8; 3],
}

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(hex: String) -> Result<Self, String> {
        let digits = hex
            .strip_prefix('#')
            .filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| format!("{hex:?} is not a #rrggbb color"))?;
        let n = u32::from_str_radix(digits, 16).map_err(|e| e.to_string())?;
        let [_, r, g, b] = n.to_be_bytes();
        Ok(Color {
            hex,
            rgb: [r, g, b],
        })
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.hex)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub name: String,
    pub description: String,
    pub background: Color,
    pub foreground: Color,
    pub cursor: Color,
    pub selection_background: Color,
    pub selection_foreground: Color,
    pub url: Color,
    /// ANSI colors 0-15, in index order.
    pub ansi: [Color; 16],
    pub starship: Starship,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Starship {
    pub dir: Color,
    pub ok: Color,
    pub err: Color,
    pub branch: Color,
    pub git: Color,
    pub duration: Color,
}

/// Parse all built-in themes. A bad manifest is a build mistake, caught by
/// the tests, so it panics instead of returning an error.
pub fn all() -> Vec<Theme> {
    MANIFESTS
        .iter()
        .map(|(name, json)| {
            let theme: Theme =
                serde_json::from_str(json).unwrap_or_else(|e| panic!("themes/{name}.json: {e}"));
            assert_eq!(&theme.name, name, "themes/{name}.json has the wrong name");
            theme
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_manifest_parses_and_is_registered() {
        let names: Vec<String> = all().into_iter().map(|t| t.name).collect();
        assert!(names.iter().any(|n| n == DEFAULT));
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/themes");
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "json") {
                let stem = path.file_stem().unwrap().to_str().unwrap().to_owned();
                assert!(names.contains(&stem), "{stem} is not listed in MANIFESTS");
            }
        }
    }

    #[test]
    fn colors_are_validated() {
        let color = Color::try_from("#0a10ff".to_owned()).unwrap();
        assert_eq!(color.rgb, [10, 16, 255]);
        for bad in ["0a10ff", "#0a10f", "#0a10fg", "#+a10ff", "#é10ff"] {
            assert!(Color::try_from(bad.to_owned()).is_err(), "{bad}");
        }
    }
}
