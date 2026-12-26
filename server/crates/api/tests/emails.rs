//! What the emails look like: a snapshot of each, the HTML version as a
//! file to open in a browser (`tests/snapshots/*.html`). After a change on
//! purpose, look at the new ones and accept them with `cargo insta review`
//! or `INSTA_UPDATE=always cargo test --test emails`.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

mod common;

use api::{
    auth::UnitSystem,
    mail::{Email, Mailer},
    notifications::{
        Actions, ActivityConflicts, EmailTransport, ImportFinished, Notification, PartWorn,
        Recipient, ServiceDue, Transport,
        activity_conflicts::ConflictItem,
        import_finished::{ImportOutcome, ImportSource},
        part_worn::WornItem,
        service_due::DueItem,
    },
};
use domain::{
    activity::Source,
    measurement::{MeasurementKind, MeasurementUnit},
    service::ServiceKind,
};
use serde_json::json;
use sqlx::PgPool;
use time::macros::datetime;
use uuid::Uuid;

/// The email for `notification`, with links if there is a web app.
async fn email(notification: Notification, web_url: Option<&str>) -> Email {
    let (mailer, outbox) = Mailer::memory();
    let transport = EmailTransport::new(mailer)
        .with_web_url(web_url.map(str::to_owned))
        .with_api_url(web_url.map(|_| "https://api.example/".to_owned()));
    let to = Recipient {
        user_id: Uuid::nil(),
        email: "rider@example.com".into(),
        unit_system: UnitSystem::Metric,
    };
    let actions = Actions {
        token: Some("token".to_owned()),
        snoozable: notification.kind().snoozable(),
    };
    transport
        .send(Uuid::nil(), &to, &notification, &actions)
        .await
        .unwrap();
    outbox.lock().unwrap().remove(0)
}

fn snapshot(name: &str, email: Email) {
    insta::assert_snapshot!(
        format!("{name}_text"),
        format!("Subject: {}\n\n{}", email.subject, email.text)
    );
    insta::assert_binary_snapshot!(&format!("{name}.html"), email.html.into_bytes());
}

const WEB: Option<&str> = Some("https://app.example/");

fn due(component: &str, bike: Option<&str>, kind: ServiceKind) -> DueItem {
    DueItem {
        rule_id: Uuid::nil(),
        component_id: Uuid::nil(),
        component: component.into(),
        bike: bike.map(str::to_owned),
        kind,
        counted_from: datetime!(2027-03-01 10:00 UTC).into(),
        never_serviced: false,
        distance: 520_400,
        moving_time: 72_000,
        days: 11,
        interval_distance: Some(500_000),
        interval_moving_time: None,
        interval_days: None,
    }
}

#[tokio::test]
async fn one_service_due() {
    // A line break in a name must not reach the subject or split a row.
    let items = vec![due("Chain\nB", Some("Gravel"), ServiceKind::Wax)];
    let email = email(Notification::ServiceDue(ServiceDue { items }), WEB).await;
    snapshot("one_service_due", email);
}

#[tokio::test]
async fn several_services_due() {
    let items = vec![
        due("Chain B", Some("Gravel"), ServiceKind::Wax),
        DueItem {
            interval_days: Some(10),
            ..due("Front <tyre>", Some("Gravel"), ServiceKind::SealantRefresh)
        },
        due("Trail bike", None, ServiceKind::Check),
    ];
    let email = email(Notification::ServiceDue(ServiceDue { items }), WEB).await;
    snapshot("several_services_due", email);
}

#[tokio::test]
async fn without_a_web_app_there_are_no_links() {
    let items = vec![due("Chain B", Some("Gravel"), ServiceKind::Wax)];
    let email = email(Notification::ServiceDue(ServiceDue { items }), None).await;
    assert!(!email.html.contains("href"), "{}", email.html);
    assert_eq!(email.unsubscribe, None);
    snapshot("without_links", email);
}

#[tokio::test]
async fn part_worn() {
    let items = vec![WornItem {
        component_id: Uuid::nil(),
        component: "Front pads".into(),
        bike: Some("Gravel".into()),
        measurement: MeasurementKind::PadThickness,
        value: 0.4,
        limit: 0.5,
        unit: MeasurementUnit::Mm,
    }];
    let email = email(Notification::PartWorn(PartWorn { items }), WEB).await;
    snapshot("part_worn", email);
}

#[tokio::test]
async fn activity_conflicts() {
    let ride = |name: Option<&str>| ConflictItem {
        conflict_id: Uuid::nil(),
        name: name.map(str::to_owned),
        started_at: datetime!(2027-03-03 14:05 UTC).into(),
        distance: 42_300,
    };
    let conflicts = ActivityConflicts {
        source: Source::Intervals,
        items: vec![ride(Some("Morning ride")), ride(None)],
    };
    let email = email(Notification::ActivityConflicts(conflicts), WEB).await;
    snapshot("activity_conflicts", email);
}

fn import(outcome: ImportOutcome) -> Notification {
    Notification::ImportFinished(ImportFinished {
        import_id: Uuid::nil(),
        source: ImportSource::StravaExport,
        outcome,
    })
}

#[tokio::test]
async fn import_ready() {
    let outcome = ImportOutcome::Ready { bikes: 1, rides: 2 };
    snapshot("import_ready", email(import(outcome), WEB).await);
}

#[tokio::test]
async fn import_failed() {
    let error = "not_a_zip".into();
    let outcome = ImportOutcome::Failed { error };
    snapshot("import_failed", email(import(outcome), WEB).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn login_code(db: PgPool) {
    let client = common::Client::new(db);
    client
        .post("/v1/login-codes", json!({"email": "rider@example.com"}))
        .await;
    let mut email = client.sent().remove(0);
    // Nothing to unsubscribe from.
    assert_eq!(email.unsubscribe, None);
    let code = email.subject.rsplit(' ').next().unwrap().to_owned();
    for text in [&mut email.subject, &mut email.text, &mut email.html] {
        assert!(text.contains(&code), "{text}");
        *text = text.replace(&code, "123456");
    }
    snapshot("login_code", email);
}
