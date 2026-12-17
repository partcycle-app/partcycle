//! Service rules that became due (see [`crate::reminders`]).

use serde::{Deserialize, Serialize};

use super::{EmailContent, Kind, Notification, one_line};
use crate::PRODUCT_NAME;

/// One or more service rules of a user that became due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceDue {
    pub items: Vec<DueItem>,
}

/// One due service rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueItem {
    pub component: String,
    /// The bike the component hangs on, if any.
    pub bike: Option<String>,
    /// Service kind, e.g. `sealant_refresh`.
    pub kind: String,
    /// E.g. `520 of 500 km, 12 of 30 days since 1 Mar 2027`, in the user's
    /// unit system.
    pub details: String,
}

impl Notification for ServiceDue {
    fn kind(&self) -> Kind {
        Kind::ServiceDue
    }

    fn email(&self) -> EmailContent {
        let items = &self.items;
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
        EmailContent { subject, body }
    }
}

fn label(kind: &str) -> String {
    kind.replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_item_names_it_in_the_subject() {
        let item = DueItem {
            component: "Front\ntyre".into(),
            bike: Some("Gravel".into()),
            kind: "sealant_refresh".into(),
            details: "35 of 30 days since 1 Mar 2027".into(),
        };
        let email = ServiceDue {
            items: vec![item.clone()],
        }
        .email();
        assert_eq!(
            email.subject,
            "Maintenance due: sealant refresh (Front tyre)"
        );
        assert!(
            email
                .body
                .contains("- Front tyre on Gravel: sealant refresh\n  35 of 30 days")
        );

        let email = ServiceDue {
            items: vec![item.clone(), item],
        }
        .email();
        assert_eq!(email.subject, "2 maintenance tasks due");
    }

    #[test]
    fn survives_storage() {
        let n = ServiceDue { items: vec![] };
        let json = serde_json::to_value(&n).unwrap();
        assert_eq!(json, serde_json::json!({"items": []}));
        let back = super::super::decode("service_due", json).unwrap();
        assert_eq!(back.kind(), Kind::ServiceDue);
        assert!(super::super::decode("import_finished", serde_json::json!({})).is_err());
    }
}
