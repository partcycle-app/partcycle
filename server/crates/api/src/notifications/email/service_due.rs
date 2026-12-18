//! The email for [`ServiceDue`].

use super::{Mail, one_line};
use crate::{PRODUCT_NAME, notifications::ServiceDue};

pub(super) fn mail(due: &ServiceDue) -> Mail {
    let items = &due.items;
    let subject = match items.as_slice() {
        [one] => one_line(&format!(
            "Maintenance due: {} ({})",
            label(&one.kind),
            one.component
        )),
        many => format!("{} maintenance tasks due", many.len()),
    };
    let mut body = String::from("Hi,\n\n");
    body.push_str(if items.len() == 1 {
        "this maintenance is due:\n\n"
    } else {
        "these maintenance tasks are due:\n\n"
    });
    for item in items {
        let place = match &item.bike {
            Some(bike) => format!("{} on {}", item.component, bike),
            None => item.component.clone(),
        };
        body.push_str(&format!(
            "- {}: {}\n  {}\n",
            one_line(&place),
            label(&item.kind),
            item.details
        ));
    }
    body.push_str(&format!(
        "\nRecord the service in {PRODUCT_NAME} to reset the reminder. \
         You will not get another one for it until then.\n\
         To stop these emails for a rule, turn off its reminder in {PRODUCT_NAME}; \
         for all maintenance emails, change your notification settings.\n"
    ));
    Mail { subject, body }
}

fn label(kind: &str) -> String {
    kind.replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::service_due::DueItem;

    #[test]
    fn one_item_names_it_in_the_subject() {
        let item = DueItem {
            component: "Front\ntyre".into(),
            bike: Some("Gravel".into()),
            kind: "sealant_refresh".into(),
            details: "35 of 30 days since 1 Mar 2027".into(),
        };
        let one = mail(&ServiceDue {
            items: vec![item.clone()],
        });
        assert_eq!(one.subject, "Maintenance due: sealant refresh (Front tyre)");
        assert!(
            one.body
                .contains("- Front tyre on Gravel: sealant refresh\n  35 of 30 days")
        );

        let two = mail(&ServiceDue {
            items: vec![item.clone(), item],
        });
        assert_eq!(two.subject, "2 maintenance tasks due");
    }
}
