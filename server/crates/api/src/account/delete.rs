//! Deleting an account.

use uuid::Uuid;

use crate::{AppState, auth, error::ApiError, integrations, strava_imports};

/// Deletes the user and all of their data. Everything in the database hangs
/// on the user and goes with them, except for login codes, which belong to an
/// address. Jobs of the user that still wait find nothing to do.
pub(super) async fn delete(state: &AppState, user_id: Uuid) -> Result<(), ApiError> {
    let access = integrations::access_tokens(state, user_id).await?;

    let mut tx = state.db.begin().await?;
    let exports = strava_imports::unread(&mut tx, user_id).await?;
    auth::delete_user(&mut tx, user_id).await?;
    tx.commit().await?;
    // Needed after going back to a backup, to delete the account again.
    tracing::info!(%user_id, "account deleted");

    // What is outside of the database. The account is gone whatever happens
    // here: the hourly cleanup catches files that stay behind.
    for id in exports {
        strava_imports::remove_export(&state.imports, id).await;
    }
    for (provider, token) in access {
        integrations::revoke(state, provider, &token).await;
    }
    Ok(())
}
