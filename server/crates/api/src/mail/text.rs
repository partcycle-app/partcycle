//! The plain-text version of an email.

use super::message::{Block, Footer, Message, one_line, shown};

pub(super) fn render(message: &Message) -> String {
    let mut parts = vec![message.heading.clone()];
    for block in &message.blocks {
        match block {
            Block::Text(text) | Block::Note(text) | Block::Code(text) => parts.push(text.clone()),
            Block::Items(items) => {
                let (items, more) = shown(items);
                let mut rows = Vec::new();
                for item in items {
                    let title = one_line(&item.title);
                    rows.push(match &item.what {
                        Some(what) => format!("- {title}: {what}\n  {}", item.detail),
                        None => format!("- {title}\n  {}", item.detail),
                    });
                }
                if more > 0 {
                    rows.push(format!("- and {more} more"));
                }
                parts.push(rows.join("\n"));
            }
            Block::Buttons(buttons) => {
                parts.extend(buttons.iter().map(|b| format!("{}:\n{}", b.label, b.url)));
            }
        }
    }
    if let Some(Footer { reason, settings }) = &message.footer {
        parts.push(match settings {
            Some(url) => format!("{reason}\nNotification settings: {url}"),
            None => reason.clone(),
        });
    }
    let mut text = parts.join("\n\n");
    text.push('\n');
    text
}
