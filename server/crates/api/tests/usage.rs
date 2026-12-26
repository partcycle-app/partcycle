//! Usage calculation against the example from the data model document:
//! a rear wheel moves with its cassette and tyre from the gravel bike to the MTB,
//! two chains rotate on the gravel bike.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

use api::components::usage::{self, Usage};
use sqlx::PgPool;
use time::{OffsetDateTime, macros::datetime};
use uuid::Uuid;

struct Fixture {
    gravel: Uuid,
    mtb: Uuid,
    wheel: Uuid,
    cassette: Uuid,
    tire: Uuid,
    chain_a: Uuid,
    chain_b: Uuid,
}

async fn user(db: &PgPool) -> Uuid {
    sqlx::query_scalar("INSERT INTO app_user (email) VALUES ('rider@example.com') RETURNING id")
        .fetch_one(db)
        .await
        .unwrap()
}

async fn component(db: &PgPool, user_id: Uuid, kind: &str, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO component (user_id, type, name) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(user_id)
    .bind(kind)
    .bind(name)
    .fetch_one(db)
    .await
    .unwrap()
}

async fn mount(
    db: &PgPool,
    child: Uuid,
    parent: Uuid,
    slot: Option<&str>,
    from: OffsetDateTime,
    until: Option<OffsetDateTime>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO mount (user_id, child_id, parent_id, slot, mounted_at, unmounted_at)
         VALUES ((SELECT user_id FROM component WHERE id = $1), $1, $2, $3, $4, $5)",
    )
    .bind(child)
    .bind(parent)
    .bind(slot)
    .bind(from)
    .bind(until)
    .execute(db)
    .await
    .map(|_| ())
}

async fn ride(db: &PgPool, user_id: Uuid, bike: Uuid, kind: &str, at: OffsetDateTime, km: i64) {
    sqlx::query(
        "INSERT INTO activity (user_id, bike_id, type, started_at, ended_at, moving_time,
                               distance, source)
         VALUES ($1, $2, $3, $4, $4 + make_interval(secs => $5), $5, $6, 'manual')",
    )
    .bind(user_id)
    .bind(bike)
    .bind(kind)
    .bind(at)
    .bind(i32::try_from(km * 120).unwrap()) // 30 km/h
    .bind(km * 1000)
    .execute(db)
    .await
    .unwrap();
}

async fn setup(db: &PgPool) -> Fixture {
    let u = user(db).await;
    let f = Fixture {
        gravel: component(db, u, "bike", "Gravel").await,
        mtb: component(db, u, "bike", "MTB").await,
        wheel: component(db, u, "rear_wheel", "Rear wheel L").await,
        cassette: component(db, u, "cassette", "Cassette K").await,
        tire: component(db, u, "tire", "Tire R").await,
        chain_a: component(db, u, "chain", "Chain A").await,
        chain_b: component(db, u, "chain", "Chain B").await,
    };

    let mar1 = datetime!(2027-03-01 00:00 UTC);
    let apr15_noon = datetime!(2027-04-15 12:00 UTC);
    let jun1 = datetime!(2027-06-01 00:00 UTC);

    mount(db, f.wheel, f.gravel, Some("rear_wheel"), mar1, Some(jun1))
        .await
        .unwrap();
    mount(db, f.wheel, f.mtb, Some("rear_wheel"), jun1, None)
        .await
        .unwrap();
    mount(db, f.cassette, f.wheel, Some("cassette"), mar1, None)
        .await
        .unwrap();
    mount(db, f.tire, f.wheel, Some("tire"), mar1, None)
        .await
        .unwrap();
    // Chain swap on the day of a ride: the morning ride still belongs to chain A.
    mount(
        db,
        f.chain_a,
        f.gravel,
        Some("chain"),
        mar1,
        Some(apr15_noon),
    )
    .await
    .unwrap();
    mount(
        db,
        f.chain_b,
        f.gravel,
        Some("chain"),
        apr15_noon,
        Some(jun1),
    )
    .await
    .unwrap();
    mount(db, f.chain_a, f.gravel, Some("chain"), jun1, None)
        .await
        .unwrap();

    ride(
        db,
        u,
        f.mtb,
        "mtb_ride",
        datetime!(2027-02-01 10:00 UTC),
        100,
    )
    .await; // before the wheel came
    ride(
        db,
        u,
        f.gravel,
        "gravel_ride",
        datetime!(2027-03-10 10:00 UTC),
        50,
    )
    .await;
    ride(
        db,
        u,
        f.gravel,
        "virtual_ride",
        datetime!(2027-03-20 18:00 UTC),
        25,
    )
    .await; // indoor
    ride(
        db,
        u,
        f.gravel,
        "gravel_ride",
        datetime!(2027-04-15 08:00 UTC),
        30,
    )
    .await; // swap day, morning
    ride(
        db,
        u,
        f.gravel,
        "gravel_ride",
        datetime!(2027-04-20 10:00 UTC),
        40,
    )
    .await;
    ride(
        db,
        u,
        f.mtb,
        "mtb_ride",
        datetime!(2027-06-05 10:00 UTC),
        20,
    )
    .await;
    ride(
        db,
        u,
        f.gravel,
        "gravel_ride",
        datetime!(2027-06-10 10:00 UTC),
        60,
    )
    .await; // the wheel is on the MTB now

    f
}

async fn km(db: &PgPool, id: Uuid) -> i64 {
    usage::for_component(db, id)
        .await
        .unwrap()
        .unwrap()
        .distance
        / 1000
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nested_component_follows_its_parent_between_bikes(db: PgPool) {
    let f = setup(&db).await;
    // Gravel via the wheel Mar–May: 50 + 25 + 30 + 40, then MTB via the wheel from June: 20.
    assert_eq!(km(&db, f.cassette).await, 165);
    // The wheel itself ignores indoor rides (off the bike on a direct-drive trainer).
    assert_eq!(km(&db, f.wheel).await, 140);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn indoor_rides_do_not_count_for_tires(db: PgPool) {
    let f = setup(&db).await;
    // Like the cassette, minus the 25 km virtual ride.
    assert_eq!(km(&db, f.tire).await, 140);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn rotating_chains_split_by_mount_time(db: PgPool) {
    let f = setup(&db).await;
    // A: 50 + 25 + 30 (morning of the swap day) + 60 (back on from June).
    assert_eq!(km(&db, f.chain_a).await, 165);
    // B: 40.
    assert_eq!(km(&db, f.chain_b).await, 40);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn bike_counts_its_own_activities(db: PgPool) {
    let f = setup(&db).await;
    assert_eq!(km(&db, f.gravel).await, 50 + 25 + 30 + 40 + 60);
    assert_eq!(km(&db, f.mtb).await, 100 + 20);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn initial_values_are_added(db: PgPool) {
    let f = setup(&db).await;
    sqlx::query(
        "UPDATE component SET initial_distance = 1200000, initial_moving_time = 7200 WHERE id = $1",
    )
    .bind(f.chain_b)
    .execute(&db)
    .await
    .unwrap();

    let usage = usage::for_component(&db, f.chain_b).await.unwrap().unwrap();
    assert_eq!(
        usage,
        Usage {
            distance: 1_240_000,
            moving_time: 2 * 3600 + 40 * 120,
        }
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unmounted_component_has_only_initial_usage(db: PgPool) {
    let u = user(&db).await;
    let spare = component(&db, u, "chain", "Spare").await;
    assert_eq!(
        usage::for_component(&db, spare).await.unwrap(),
        Some(Usage {
            distance: 0,
            moving_time: 0
        })
    );
    assert_eq!(
        usage::for_component(&db, Uuid::new_v4()).await.unwrap(),
        None
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn component_cannot_be_mounted_twice_at_once(db: PgPool) {
    let f = setup(&db).await;
    // Chain B is on the gravel bike until June 1st, so it cannot be on the MTB in May.
    let err = mount(
        &db,
        f.chain_b,
        f.mtb,
        Some("chain"),
        datetime!(2027-05-01 00:00 UTC),
        None,
    )
    .await
    .unwrap_err();
    assert_constraint(err, "mount_child_no_overlap");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn slot_cannot_be_taken_twice_at_once(db: PgPool) {
    let f = setup(&db).await;
    let u: Uuid = sqlx::query_scalar("SELECT user_id FROM component WHERE id = $1")
        .bind(f.tire)
        .fetch_one(&db)
        .await
        .unwrap();
    let second = component(&db, u, "tire", "Second tire").await;
    let err = mount(
        &db,
        second,
        f.wheel,
        Some("tire"),
        datetime!(2027-07-01 00:00 UTC),
        None,
    )
    .await
    .unwrap_err();
    assert_constraint(err, "mount_slot_no_overlap");
}

fn assert_constraint(err: sqlx::Error, name: &str) {
    let db_err = err.as_database_error().expect("database error");
    assert_eq!(db_err.constraint(), Some(name), "{db_err}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn bulk_usage_matches_single_queries(db: PgPool) {
    let f = setup(&db).await;
    let ids = [
        f.gravel, f.mtb, f.wheel, f.cassette, f.tire, f.chain_a, f.chain_b,
    ];
    let all = usage::for_components(&db, &ids).await.unwrap();
    assert_eq!(all.len(), ids.len());
    for id in ids {
        let single = usage::for_component(&db, id).await.unwrap().unwrap();
        assert_eq!(all[&id], single, "{id}");
    }
}

/// A cassette older than its wheel, which later moves to another bike: the time
/// before the wheel is a mount directly on the first bike, wherever the wheel
/// was then. Time in stock belongs to no bike.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_part_older_than_its_wheel_moves_with_it(db: PgPool) {
    let u = user(&db).await;
    let a = component(&db, u, "bike", "A").await;
    let b = component(&db, u, "bike", "B").await;
    let wheel = component(&db, u, "rear_wheel", "Wheel").await;
    let cassette = component(&db, u, "cassette", "Cassette").await;
    let feb = datetime!(2027-02-01 00:00 UTC);
    let mar = datetime!(2027-03-01 00:00 UTC);
    let apr = datetime!(2027-04-01 00:00 UTC);
    let may = datetime!(2027-05-01 00:00 UTC);
    let jan = datetime!(2027-01-01 00:00 UTC);
    let other = component(&db, u, "cassette", "Other").await;
    for (child, parent, slot, from, until) in [
        // The wheel comes from B, where another cassette sat on it.
        (wheel, b, Some("rear_wheel"), jan, Some(mar)),
        (other, wheel, Some("cassette"), jan, Some(mar)),
        (cassette, a, None, feb, Some(mar)),
        (cassette, wheel, Some("cassette"), mar, None),
        (wheel, a, Some("rear_wheel"), mar, Some(apr)),
        (wheel, b, Some("rear_wheel"), may, None),
    ] {
        mount(&db, child, parent, slot, from, until).await.unwrap();
    }
    // Before the cassette, before the wheel, with it, in stock, on B. A ride
    // on each bike in every month, one kilometre more each time.
    for (bike, hour, first) in [(a, 8, 1), (b, 12, 100)] {
        for (km, start) in (first..).zip([
            datetime!(2027-01-10 00:00 UTC),
            datetime!(2027-02-10 00:00 UTC),
            datetime!(2027-03-10 00:00 UTC),
            datetime!(2027-04-10 00:00 UTC),
            datetime!(2027-05-10 00:00 UTC),
        ]) {
            let at = start + time::Duration::hours(hour);
            ride(&db, u, bike, "ride", at, km).await;
        }
    }
    let km = async |part: Uuid| {
        usage::for_component(&db, part)
            .await
            .unwrap()
            .unwrap()
            .distance
            / 1000
    };
    assert_eq!(km(wheel).await, 100 + 101 + 3 + 104);
    assert_eq!(km(other).await, 100 + 101);
    assert_eq!(km(cassette).await, 2 + 3 + 104);

    // Something that is mounted now always has a place.
    let bottom = component(&db, u, "bottom_bracket", "BB").await;
    let err = mount(&db, bottom, a, None, feb, None).await.unwrap_err();
    assert!(err.to_string().contains("mount_open_has_slot"), "{err}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn history_has_the_usage_at_each_event(db: PgPool) {
    let f = setup(&db).await;
    sqlx::query("UPDATE component SET initial_distance = 7000 WHERE id = $1")
        .bind(f.chain_a)
        .execute(&db)
        .await
        .unwrap();
    // Waxed and measured at once, at the very start of a ride: it counts for what follows.
    let waxed = datetime!(2027-03-20 18:00 UTC);
    sqlx::query(
        "INSERT INTO service_event (component_id, performed_at, kind) VALUES ($1, $2, 'wax')",
    )
    .bind(f.chain_a)
    .bind(waxed)
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO measurement (component_id, kind, value, measured_at)
         VALUES ($1, 'chain_elongation', 0.1, $2), ($1, 'chain_elongation', 0.2, $3)",
    )
    .bind(f.chain_a)
    .bind(waxed)
    .bind(datetime!(2027-07-01 00:00 UTC))
    .execute(&db)
    .await
    .unwrap();

    let points: Vec<_> = usage::history(&db, f.chain_a)
        .await
        .unwrap()
        .into_iter()
        .map(|p| (p.at.0, p.usage.distance / 1000))
        .collect();
    assert_eq!(
        points,
        [
            (datetime!(2027-03-01 00:00 UTC), 7),
            (waxed, 57),
            (datetime!(2027-04-15 12:00 UTC), 112),
            // Off the bike in between: the 40 km of April belong to chain B.
            (datetime!(2027-06-01 00:00 UTC), 112),
            (datetime!(2027-07-01 00:00 UTC), 172),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn history_follows_the_wheel_a_part_hangs_on(db: PgPool) {
    let f = setup(&db).await;
    let checked = datetime!(2027-06-07 00:00 UTC);
    sqlx::query(
        "INSERT INTO measurement (component_id, kind, value, measured_at)
         VALUES ($1, 'tread_depth', 3, $2)",
    )
    .bind(f.tire)
    .bind(checked)
    .execute(&db)
    .await
    .unwrap();

    let points: Vec<_> = usage::history(&db, f.tire)
        .await
        .unwrap()
        .into_iter()
        .map(|p| (p.at.0, p.usage.distance / 1000))
        .collect();
    let mar1 = datetime!(2027-03-01 00:00 UTC);
    let jun1 = datetime!(2027-06-01 00:00 UTC);
    // The wheel changed bikes in June. Without the indoor ride.
    assert_eq!(points, [(mar1, 0), (jun1, 120), (checked, 140)]);

    let bikes: Vec<_> = usage::times_on_bikes(&db, f.tire)
        .await
        .unwrap()
        .into_iter()
        .map(|t| (t.bike_id, t.from.map(|at| at.0), t.until.map(|at| at.0)))
        .collect();
    assert_eq!(
        bikes,
        [
            (f.gravel, Some(mar1), Some(jun1)),
            (f.mtb, Some(jun1), None)
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn mounts_in_a_row_on_one_bike_are_one_time(db: PgPool) {
    let f = setup(&db).await;
    let u: Uuid = sqlx::query_scalar("SELECT user_id FROM component WHERE id = $1")
        .bind(f.wheel)
        .fetch_one(&db)
        .await
        .unwrap();
    // Older than the wheel it hangs on: first directly on the bike.
    let rotor = component(&db, u, "rotor", "Rotor").await;
    let feb1 = datetime!(2027-02-01 00:00 UTC);
    let mar1 = datetime!(2027-03-01 00:00 UTC);
    mount(&db, rotor, f.gravel, None, feb1, Some(mar1))
        .await
        .unwrap();
    mount(&db, rotor, f.wheel, Some("rotor"), mar1, None)
        .await
        .unwrap();
    let bikes = usage::times_on_bikes(&db, rotor).await.unwrap();
    assert_eq!(bikes.len(), 2);
    assert_eq!(bikes[0].from.unwrap().0, feb1);
    assert_eq!(bikes[1].bike_id, f.mtb);
}
