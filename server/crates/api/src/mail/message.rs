//! What an email says, without any markup.

/// The content of an email. All texts are plain: the HTML version escapes
/// them, so names users chose can go in as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub subject: String,
    /// What a mail app shows next to the subject in the list of emails.
    pub preheader: String,
    pub heading: String,
    pub blocks: Vec<Block>,
    pub footer: Option<Footer>,
}

/// One part of an email, from top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A paragraph.
    Text(String),
    /// What the email is about, one row each. Only the first
    /// `MAX_ITEMS` are shown, then how many more there are.
    Items(Vec<Item>),
    /// A code to type in or copy.
    Code(String),
    /// What the user can do; the first one is the main action. Nothing if
    /// empty.
    Buttons(Vec<Button>),
    /// A paragraph of less weight.
    Note(String),
}

/// More rows than this are only counted. Gmail cuts off emails above
/// 102 KB, buttons and footer included.
pub const MAX_ITEMS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub title: String,
    /// What is to say about it, e.g. the service that is due.
    pub what: Option<String>,
    /// The numbers behind it.
    pub detail: String,
    /// Its page in the web app.
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    pub url: String,
}

/// Why the user gets the email and where to change that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footer {
    pub reason: String,
    /// The web app's page to stop this kind of email.
    pub unsubscribe: Option<String>,
    /// The notification settings in the web app.
    pub settings: Option<String>,
}

/// Splits rows into those to show and the number of those left out.
pub(super) fn shown(items: &[Item]) -> (&[Item], usize) {
    let (shown, rest) = items.split_at(items.len().min(MAX_ITEMS));
    (shown, rest.len())
}

/// Text for a header or one line: no line breaks or other control
/// characters.
pub fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
