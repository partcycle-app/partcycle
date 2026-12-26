//! The HTML version of an email.

use anyhow::Context;
use askama::Template;

use super::{
    message::{Block, Message, shown},
    theme::{DARK, LIGHT, Palette},
};
use crate::PRODUCT_NAME;

#[derive(Template)]
#[template(path = "email.html")]
struct Layout<'a> {
    product: &'static str,
    message: &'a Message,
    /// The logo's address. Mail apps often block images, so the name next to
    /// it is text.
    logo: Option<String>,
    /// Goes into the elements themselves, for mail apps that drop style
    /// sheets.
    light: Palette,
    /// Replaces it in mail apps that know dark mode.
    dark: Palette,
}

pub(super) fn render(message: &Message, web_url: Option<&str>) -> anyhow::Result<String> {
    Layout {
        product: PRODUCT_NAME,
        message,
        // The app icon: its dark tile works on both grounds.
        logo: web_url.map(|web| format!("{web}/icons/icon-192.png")),
        light: LIGHT,
        dark: DARK,
    }
    .render()
    .context("the email template failed")
}

/// `sealant refresh` as a line of its own: `Sealant refresh`.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Rounded corners for a row: 20 px at the ends of the list, 4 px between
/// rows, as in the app.
fn corners(first: bool, last: bool) -> &'static str {
    match (first, last) {
        (true, true) => "20px",
        (true, false) => "20px 20px 4px 4px",
        (false, true) => "4px 4px 20px 20px",
        (false, false) => "4px",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::message::{Button, Footer, Item, MAX_ITEMS},
        *,
    };

    fn message(items: Vec<Item>) -> Message {
        Message {
            subject: "Subject".into(),
            preheader: "Preheader".into(),
            heading: "Heading".into(),
            blocks: vec![
                Block::Items(items),
                Block::Buttons(vec![Button {
                    label: "Open".into(),
                    url: "https://app.example/?a=1&b=2".into(),
                }]),
            ],
            footer: Some(Footer {
                reason: "Because.".into(),
                unsubscribe: None,
                settings: None,
            }),
        }
    }

    fn item(title: &str) -> Item {
        Item {
            title: title.into(),
            what: None,
            detail: "Detail".into(),
            link: Some("https://app.example/parts/00000000-0000-0000-0000-000000000000".into()),
        }
    }

    #[test]
    fn escapes_what_users_typed() {
        let html = render(&message(vec![item(r#"<img src=x onerror="a()">"#)]), None).unwrap();
        assert!(!html.contains("<img"), "{html}");
        assert!(!html.contains(r#"onerror=""#), "{html}");
    }

    #[test]
    fn stays_below_the_size_gmail_cuts_off() {
        let html = render(
            &message(vec![item(&"x".repeat(200)); 500]),
            Some("https://app.example"),
        )
        .unwrap();
        assert!(html.len() < 102_000, "{} bytes", html.len());
        assert!(html.contains(&format!("and {} more", 500 - MAX_ITEMS)));
    }
}
