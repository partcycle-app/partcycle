//! Loading and changing bikes in the database.

use domain::{part::BikeType, timestamp::Timestamp};
use serde::Serialize;
// Dynamic SQL below only splices in constant fragments; values are bound.
use sqlx::{AssertSqlSafe, PgConnection};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    components::{
        store::{ComponentNode, Status, mounted_tree},
        usage::{self, Usage},
    },
    error::ApiError,
    fields::Day,
};

/// A bike with its total usage.
#[derive(Debug, Serialize, ToSchema)]
pub struct Bike {
    pub id: Uuid,
    #[schema(example = "Gravel")]
    pub name: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub purchased_at: Option<Day>,
    /// Decimal string, e.g. `"2499.00"`.
    pub price: Option<String>,
    /// Metres ridden before the first recorded activity.
    pub initial_distance: i64,
    /// Seconds ridden before the first recorded activity.
    pub initial_moving_time: i64,
    pub retired_at: Option<Timestamp>,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    /// `null` until the user picks one, e.g. for bikes from the Strava import.
    pub bike_type: Option<BikeType>,
    /// New activities go to the default bike unless the client picks a bike
    /// or leaves them unassigned.
    pub is_default: bool,
    /// Total usage including the initial values.
    pub usage: Usage,
}

/// A bike with the tree of components currently mounted on it.
#[derive(Debug, Serialize, ToSchema)]
pub struct BikeDetail {
    #[serde(flatten)]
    pub bike: Bike,
    /// Components mounted directly on the bike, each with its own subtree.
    pub components: Vec<ComponentNode>,
}

#[derive(Debug, sqlx::FromRow)]
struct BikeRow {
    id: Uuid,
    name: String,
    brand: Option<String>,
    model: Option<String>,
    purchased_at: Option<Date>,
    price: Option<String>,
    initial_distance: i64,
    initial_moving_time: i64,
    retired_at: Option<OffsetDateTime>,
    notes: Option<String>,
    created_at: OffsetDateTime,
    bike_type: Option<BikeType>,
    is_default: bool,
}

impl BikeRow {
    fn into_bike(self, usage: Usage) -> Bike {
        Bike {
            id: self.id,
            name: self.name,
            brand: self.brand,
            model: self.model,
            purchased_at: self.purchased_at.map(Day),
            price: self.price,
            initial_distance: self.initial_distance,
            initial_moving_time: self.initial_moving_time,
            retired_at: self.retired_at.map(Timestamp),
            notes: self.notes,
            created_at: self.created_at.into(),
            bike_type: self.bike_type,
            is_default: self.is_default,
            usage,
        }
    }
}

const BIKE_SELECT: &str = "SELECT c.id, c.name, c.brand, c.model, c.purchased_at, \
     c.price::text AS price, c.initial_distance, c.initial_moving_time, c.retired_at, c.notes, \
     c.created_at, bp.bike_type, (c.id = u.default_bike_id) IS TRUE AS is_default \
     FROM component c JOIN app_user u ON u.id = c.user_id \
     LEFT JOIN bike_profile bp ON bp.component_id = c.id \
     WHERE c.type = 'bike' AND c.user_id = $1";

pub async fn load(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<BikeDetail, ApiError> {
    let row: BikeRow = sqlx::query_as(AssertSqlSafe(format!("{BIKE_SELECT} AND c.id = $2")))
        .bind(user_id)
        .bind(id)
        .fetch_optional(&mut *db)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let usage = usage::for_component(&mut *db, id)
        .await?
        .unwrap_or_default();
    let components = mounted_tree(db, user_id, id).await?;
    Ok(BikeDetail {
        bike: row.into_bike(usage),
        components,
    })
}

/// Makes `id` the default bike of the user, or stops it being the one.
pub(crate) async fn set_default(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    is_default: bool,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE app_user SET default_bike_id = CASE WHEN $3 THEN $2 END
         WHERE id = $1 AND ($3 OR default_bike_id = $2)",
    )
    .bind(user_id)
    .bind(id)
    .bind(is_default)
    .execute(db)
    .await?;
    Ok(())
}

/// Sets or clears the bike type. Refused (`409 slot_in_use`) while a part
/// is mounted in a slot the new type does not have, e.g. a rear shock when
/// a full suspension bike becomes a hardtail.
pub async fn set_type(
    db: &mut PgConnection,
    id: Uuid,
    bike_type: Option<BikeType>,
) -> Result<(), ApiError> {
    let in_use: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM mount m
             JOIN slot s ON s.parent_type = 'bike' AND s.key = m.slot
             WHERE m.parent_id = $1 AND m.unmounted_at IS NULL
               AND s.bike_types IS NOT NULL
               AND NOT COALESCE($2 = ANY (s.bike_types), false))",
    )
    .bind(id)
    .bind(bike_type)
    .fetch_one(&mut *db)
    .await?;
    if in_use {
        return Err(ApiError::conflict("slot_in_use"));
    }
    sqlx::query(
        "INSERT INTO bike_profile (component_id, bike_type) VALUES ($1, $2)
         ON CONFLICT (component_id) DO UPDATE SET bike_type = EXCLUDED.bike_type",
    )
    .bind(id)
    .bind(bike_type)
    .execute(&mut *db)
    .await?;
    Ok(())
}

/// The user's bikes in creation order, those after the id `after`, at most
/// `limit`.
pub async fn list(
    db: &mut PgConnection,
    user_id: Uuid,
    status: Status,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Bike>, ApiError> {
    let rows: Vec<BikeRow> = sqlx::query_as(AssertSqlSafe(format!(
        "{BIKE_SELECT} AND {} AND ($2::uuid IS NULL OR c.id > $2)
         ORDER BY c.id LIMIT $3",
        status.condition()
    )))
    .bind(user_id)
    .bind(after)
    .bind(limit)
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let usage = usage::for_components(&mut *db, &ids).await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let u = usage.get(&row.id).copied().unwrap_or_default();
            row.into_bike(u)
        })
        .collect())
}

/// Checks that `bike_id` is one of the user's bikes (`unknown_bike` otherwise).
pub async fn check_bike(
    db: &mut PgConnection,
    user_id: Uuid,
    bike_id: Option<Uuid>,
) -> Result<(), ApiError> {
    let Some(bike_id) = bike_id else {
        return Ok(());
    };
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM component WHERE id = $1 AND user_id = $2 AND type = 'bike'",
    )
    .bind(bike_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    found.map(|_| ()).ok_or(ApiError::invalid("unknown_bike"))
}

/// The user's default bike, if there is one.
pub async fn default_bike(db: &mut PgConnection, user_id: Uuid) -> Result<Option<Uuid>, ApiError> {
    let id: Option<Uuid> = sqlx::query_scalar("SELECT default_bike_id FROM app_user WHERE id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await?;
    Ok(id)
}
