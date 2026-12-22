//! The editable fields bikes and other components share: as sent, checked
//! and stored.

use domain::{
    part::ComponentType,
    rule::{MAX_DISTANCE, MAX_MOVING_TIME},
    timestamp::Timestamp,
};
use serde::Deserialize;
use sqlx::{PgConnection, PgExecutor};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::mounts;
use crate::{
    error::ApiError,
    fields::{self, Day, MAX_NAME_LEN, MAX_NOTES_LEN, nullable},
};

/// Editable fields shared by bikes and components, as sent on create.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NewFields {
    #[schema(example = "Chain A")]
    pub name: String,
    #[serde(default)]
    pub brand: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub purchased_at: Option<Day>,
    /// Decimal string with up to two decimals, e.g. `"49.99"`.
    #[serde(default)]
    #[schema(example = "49.99")]
    pub price: Option<String>,
    /// Metres ridden before the first recorded activity.
    #[serde(default)]
    #[schema(minimum = 0)]
    pub initial_distance: i64,
    /// Seconds ridden before the first recorded activity.
    #[serde(default)]
    #[schema(minimum = 0)]
    pub initial_moving_time: i64,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Merge patch of the shared fields: absent keeps, `null` clears.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct FieldsPatch {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    pub brand: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    pub model: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Day>)]
    pub purchased_at: Option<Option<Day>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>, example = "49.99")]
    pub price: Option<Option<String>>,
    #[schema(minimum = 0)]
    pub initial_distance: Option<i64>,
    #[schema(minimum = 0)]
    pub initial_moving_time: Option<i64>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<String>)]
    pub notes: Option<Option<String>>,
    /// Retiring closes the open mounts of the component and of everything
    /// mounted on it at this time. `null` reactivates it, without remounting.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Timestamp>)]
    pub retired_at: Option<Option<Timestamp>>,
}

/// Validated values of the shared fields, ready to be written.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Fields {
    pub name: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub purchased_at: Option<Date>,
    pub price: Option<String>,
    pub initial_distance: i64,
    pub initial_moving_time: i64,
    pub notes: Option<String>,
    pub retired_at: Option<OffsetDateTime>,
}

impl Fields {
    pub fn from_new(new: NewFields) -> Result<Self, ApiError> {
        Ok(Self {
            name: fields::name(&new.name)?,
            brand: fields::optional_text(new.brand.as_deref(), MAX_NAME_LEN, "invalid_brand")?,
            model: fields::optional_text(new.model.as_deref(), MAX_NAME_LEN, "invalid_model")?,
            purchased_at: new.purchased_at.map(|d| d.0),
            price: fields::price(new.price.as_deref())?,
            initial_distance: fields::initial_usage(
                new.initial_distance,
                MAX_DISTANCE,
                "invalid_initial_distance",
            )?,
            initial_moving_time: fields::initial_usage(
                new.initial_moving_time,
                i64::from(MAX_MOVING_TIME),
                "invalid_initial_moving_time",
            )?,
            notes: fields::optional_text(new.notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?,
            retired_at: None,
        })
    }

    /// Applies a patch on top of the stored values.
    fn patched(mut self, patch: FieldsPatch) -> Result<Self, ApiError> {
        if let Some(name) = patch.name {
            self.name = fields::name(&name)?;
        }
        if let Some(brand) = patch.brand {
            self.brand = fields::optional_text(brand.as_deref(), MAX_NAME_LEN, "invalid_brand")?;
        }
        if let Some(model) = patch.model {
            self.model = fields::optional_text(model.as_deref(), MAX_NAME_LEN, "invalid_model")?;
        }
        if let Some(purchased_at) = patch.purchased_at {
            self.purchased_at = purchased_at.map(|d| d.0);
        }
        if let Some(price) = patch.price {
            self.price = fields::price(price.as_deref())?;
        }
        if let Some(distance) = patch.initial_distance {
            self.initial_distance =
                fields::initial_usage(distance, MAX_DISTANCE, "invalid_initial_distance")?;
        }
        if let Some(time) = patch.initial_moving_time {
            self.initial_moving_time = fields::initial_usage(
                time,
                i64::from(MAX_MOVING_TIME),
                "invalid_initial_moving_time",
            )?;
        }
        if let Some(notes) = patch.notes {
            self.notes = fields::optional_text(notes.as_deref(), MAX_NOTES_LEN, "invalid_notes")?;
        }
        if let Some(retired_at) = patch.retired_at {
            self.retired_at = retired_at.map(|t| t.0);
        }
        Ok(self)
    }

    /// Loads the stored fields of a component of the user and locks its row.
    async fn load_for_update(
        db: impl PgExecutor<'_>,
        user_id: Uuid,
        id: Uuid,
        bike: bool,
    ) -> Result<Self, ApiError> {
        sqlx::query_as(
            "SELECT name, brand, model, purchased_at, price::text AS price, initial_distance,
                    initial_moving_time, notes, retired_at
             FROM component
             WHERE id = $1 AND user_id = $2 AND (type = 'bike') = $3
             FOR UPDATE",
        )
        .bind(id)
        .bind(user_id)
        .bind(bike)
        .fetch_optional(db)
        .await?
        .ok_or_else(ApiError::not_found)
    }

    /// Writes the fields to an existing component.
    async fn update(&self, db: impl PgExecutor<'_>, id: Uuid) -> Result<(), ApiError> {
        sqlx::query(
            "UPDATE component
             SET name = $2, brand = $3, model = $4, purchased_at = $5, price = $6::numeric,
                 initial_distance = $7, initial_moving_time = $8, notes = $9, retired_at = $10
             WHERE id = $1",
        )
        .bind(id)
        .bind(&self.name)
        .bind(&self.brand)
        .bind(&self.model)
        .bind(self.purchased_at)
        .bind(&self.price)
        .bind(self.initial_distance)
        .bind(self.initial_moving_time)
        .bind(&self.notes)
        .bind(self.retired_at)
        .execute(db)
        .await?;
        Ok(())
    }

    /// Inserts a new component and returns its id.
    pub async fn insert(
        &self,
        db: impl PgExecutor<'_>,
        user_id: Uuid,
        r#type: ComponentType,
        catalog_item_id: Option<Uuid>,
    ) -> Result<Uuid, ApiError> {
        let id = sqlx::query_scalar(
            "INSERT INTO component (user_id, type, name, brand, model, purchased_at, price,
                                    initial_distance, initial_moving_time, notes, catalog_item_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7::numeric, $8, $9, $10, $11)
             RETURNING id",
        )
        .bind(user_id)
        .bind(r#type)
        .bind(&self.name)
        .bind(&self.brand)
        .bind(&self.model)
        .bind(self.purchased_at)
        .bind(&self.price)
        .bind(self.initial_distance)
        .bind(self.initial_moving_time)
        .bind(&self.notes)
        .bind(catalog_item_id)
        .fetch_one(db)
        .await?;
        Ok(id)
    }
}

/// Applies a patch to a bike (`bike`) or another component of the user, and
/// closes its open mounts if that retires it.
pub async fn patch(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    bike: bool,
    patch: FieldsPatch,
) -> Result<(), ApiError> {
    let stored = Fields::load_for_update(&mut *db, user_id, id, bike).await?;
    let was_retired = stored.retired_at.is_some();
    let fields = stored.patched(patch)?;
    fields.update(&mut *db, id).await?;
    if let (false, Some(at)) = (was_retired, fields.retired_at) {
        mounts::close_all(&mut *db, id, at).await?;
    }
    Ok(())
}
