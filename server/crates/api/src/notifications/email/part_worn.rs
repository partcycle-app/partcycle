//! The email for [`PartWorn`].

use super::{Links, first_and_more, parts_path, place};
use crate::{
    PRODUCT_NAME,
    mail::{Block, Item, Message},
    notifications::{PartWorn, part_worn::WornItem},
};

pub(super) fn message(worn: &PartWorn, links: &Links) -> Message {
    let items = &worn.items;
    let (subject, heading) = match items.as_slice() {
        [one] => (
            format!("Worn out: {}", one.component),
            "A part is worn out".to_owned(),
        ),
        many => {
            let heading = format!("{} parts worn out", many.len());
            (heading.clone(), heading)
        }
    };
    let preheader = items.first().map(|item| {
        let place = place(&item.component, item.bike.as_deref());
        first_and_more(format!("{place}: {}", measured(item)), items.len())
    });
    let rows = items.iter().map(|item| Item {
        title: place(&item.component, item.bike.as_deref()),
        what: Some(measured(item)),
        detail: format!("Limit {} {}", item.limit, item.unit.symbol()),
        link: links.part(item.component_id, item.bike.as_deref()),
    });
    let path = parts_path(
        items
            .iter()
            .map(|item| (item.component_id, item.bike.as_deref())),
    );
    Message {
        subject,
        preheader: preheader.unwrap_or_default(),
        heading,
        blocks: vec![
            Block::Items(rows.collect()),
            links.buttons(&format!("Open {PRODUCT_NAME}"), &path),
            Block::Note(format!(
                "This is what your latest measurement shows. Replace it soon and \
                 record the new part in {PRODUCT_NAME}."
            )),
        ],
        footer: Some(links.footer("You get this email because reminders for worn parts are on.")),
    }
}

/// E.g. `pad thickness 0.4 mm`.
fn measured(item: &WornItem) -> String {
    format!(
        "{} {} {}",
        item.measurement.as_str().replace('_', " "),
        item.value,
        item.unit.symbol()
    )
}
