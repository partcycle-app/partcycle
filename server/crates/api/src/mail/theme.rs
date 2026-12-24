//! The colours of emails, copied from `design/tokens`. A test compares
//! them, so the server needs no code generation for a handful of values.

pub(super) struct Palette {
    pub background: &'static str,
    pub surface: &'static str,
    pub raised: &'static str,
    pub foreground: &'static str,
    pub muted: &'static str,
    pub primary: &'static str,
    pub on_primary: &'static str,
}

/// The colours of a button, and the classes that swap them in dark mode.
pub(super) struct ButtonLook {
    pub fill: &'static str,
    pub fill_class: &'static str,
    pub text: &'static str,
    pub text_class: &'static str,
}

impl Palette {
    /// The main action is amber, everything else tonal.
    pub(super) fn button(&self, main: bool) -> ButtonLook {
        if main {
            ButtonLook {
                fill: self.primary,
                fill_class: "primary",
                text: self.on_primary,
                text_class: "on-primary",
            }
        } else {
            ButtonLook {
                fill: self.raised,
                fill_class: "raised",
                text: self.foreground,
                text_class: "foreground",
            }
        }
    }
}

pub(super) const LIGHT: Palette = Palette {
    background: "#EDF1F4",
    surface: "#FFFFFF",
    raised: "#DFE6EB",
    foreground: "#12191F",
    muted: "#53606C",
    primary: "#F5A623",
    on_primary: "#1B1202",
};

pub(super) const DARK: Palette = Palette {
    background: "#0D1115",
    surface: "#1A2027",
    raised: "#242C35",
    foreground: "#EFF3F6",
    muted: "#A3AFBB",
    primary: "#F5A623",
    on_primary: "#1B1202",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_design_tokens() {
        for (name, palette) in [("light", LIGHT), ("dark", DARK)] {
            let path = format!(
                "{}/../../../design/tokens/{name}.tokens.json",
                env!("CARGO_MANIFEST_DIR")
            );
            let tokens: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            for (token, value) in [
                ("background", palette.background),
                ("surface", palette.surface),
                ("raised", palette.raised),
                ("foreground", palette.foreground),
                ("muted", palette.muted),
                ("primary", palette.primary),
                ("on-primary", palette.on_primary),
            ] {
                assert_eq!(
                    tokens["color"][token]["$value"]["hex"], value,
                    "{name} {token}"
                );
            }
        }
    }
}
