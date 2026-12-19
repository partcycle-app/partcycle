//! The email for [`PartWorn`].

use super::{Mail, one_line};
use crate::{PRODUCT_NAME, notifications::PartWorn};

pub(super) fn mail(worn: &PartWorn, snooze: Option<&str>) -> Mail {
    let items = &worn.items;
    let subject = match items.as_slice() {
        [one] => one_line(&format!("Worn out: {}", one.component)),
        many => format!("{} parts worn out", many.len()),
    };
    let mut body = String::from("Hi,\n\n");
    body.push_str(if items.len() == 1 {
        "your latest measurement shows this part is worn out:\n\n"
    } else {
        "your latest measurements show these parts are worn out:\n\n"
    });
    for item in items {
        let place = match &item.bike {
            Some(bike) => format!("{} on {}", item.component, bike),
            None => item.component.clone(),
        };
        let unit = match item.measurement.unit() {
            "percent" => " %",
            _ => " mm",
        };
        body.push_str(&format!(
            "- {}: {} {}{unit} (limit {}{unit})\n",
            one_line(&place),
            item.measurement.as_str().replace('_', " "),
            item.value,
            item.limit,
        ));
    }
    if let Some(link) = snooze {
        body.push_str(&format!("\nNot now? Remind me later:\n{link}\n"));
    }
    body.push_str(&format!(
        "\nReplace it soon and record the new part in {PRODUCT_NAME}.\n"
    ));
    Mail { subject, body }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::part_worn::WornItem;

    #[test]
    fn lists_the_measurement_and_limit() {
        let item = WornItem {
            component_id: uuid::Uuid::nil(),
            component: "Front pads".into(),
            bike: Some("Gravel".into()),
            measurement: crate::services::MeasurementKind::PadThickness,
            value: 0.4,
            limit: 0.5,
            unit: "mm".into(),
        };
        let mail = mail(&PartWorn { items: vec![item] }, None);
        assert_eq!(mail.subject, "Worn out: Front pads");
        assert!(
            mail.body
                .contains("- Front pads on Gravel: pad thickness 0.4 mm (limit 0.5 mm)\n"),
            "{}",
            mail.body
        );
    }
}
