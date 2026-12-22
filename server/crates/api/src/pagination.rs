//! Cursor pagination: `?limit=50&cursor=...` -> `{"items": [...], "next_cursor": "..."}`.
//!
//! Cursors are opaque to clients. Internally a cursor is the hex-encoded sort
//! key of the last item on the page, so each endpoint decides what goes in it.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::ApiError;

pub const DEFAULT_LIMIT: u32 = 50;
pub const MAX_LIMIT: u32 = 200;

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageParams {
    /// Items per page, 1 to 200.
    #[param(minimum = 1, maximum = 200, default = 50)]
    pub limit: Option<u32>,
    /// `next_cursor` of the previous page.
    pub cursor: Option<String>,
}

impl PageParams {
    /// The validated limit.
    pub fn limit(&self) -> Result<u32, ApiError> {
        match self.limit {
            None => Ok(DEFAULT_LIMIT),
            Some(n @ 1..=MAX_LIMIT) => Ok(n),
            Some(_) => Err(ApiError::invalid("invalid_query")),
        }
    }

    /// The decoded cursor, `None` on the first page.
    pub fn cursor(&self) -> Result<Option<String>, ApiError> {
        self.cursor
            .as_deref()
            .map(|c| {
                hex::decode(c)
                    .ok()
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .ok_or(ApiError::invalid("invalid_cursor"))
            })
            .transpose()
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Pass as `cursor` to get the next page; `null` on the last page.
    pub next_cursor: Option<String>,
}

impl<T> Page<T> {
    /// A page from up to `limit + 1` fetched items: the extra item only
    /// signals that there is a next page.
    pub fn new(mut items: Vec<T>, limit: u32, key: impl Fn(&T) -> String) -> Self {
        let limit = limit as usize;
        let next_cursor = if items.len() > limit {
            items.truncate(limit);
            items.last().map(|last| hex::encode(key(last)))
        } else {
            None
        };
        Self { items, next_cursor }
    }

    /// A collection that is small by nature and always fits on one page.
    pub fn single(items: Vec<T>) -> Self {
        Self {
            items,
            next_cursor: None,
        }
    }
}

/// Decodes the cursor of a list ordered by id: the id of the last item.
pub fn parse_id(params: &PageParams) -> Result<Option<uuid::Uuid>, ApiError> {
    params
        .cursor()?
        .map(|c| c.parse().map_err(|_| ApiError::invalid("invalid_cursor")))
        .transpose()
}

/// Cursor for lists ordered by a timestamp and id, newest first:
/// `"<RFC 3339>|<id>"` of the last item on the page.
pub fn time_id_key(at: time::OffsetDateTime, id: uuid::Uuid) -> String {
    let at = at
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    format!("{at}|{id}")
}

/// Decodes a cursor made by [`time_id_key`].
pub fn parse_time_id(
    params: &PageParams,
) -> Result<Option<(time::OffsetDateTime, uuid::Uuid)>, ApiError> {
    params
        .cursor()?
        .map(|c| {
            c.split_once('|')
                .and_then(|(at, id)| {
                    let at = time::OffsetDateTime::parse(
                        at,
                        &time::format_description::well_known::Rfc3339,
                    )
                    .ok()?;
                    Some((at, id.parse().ok()?))
                })
                .ok_or(ApiError::invalid("invalid_cursor"))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_cuts_extra_item_and_sets_cursor() {
        let page = Page::new(vec![1, 2, 3], 2, std::string::ToString::to_string);
        assert_eq!(page.items, vec![1, 2]);
        let params = PageParams {
            limit: None,
            cursor: page.next_cursor,
        };
        assert_eq!(params.cursor().unwrap(), Some("2".to_owned()));

        let last = Page::new(vec![1, 2], 2, std::string::ToString::to_string);
        assert_eq!(last.next_cursor, None);
    }

    #[test]
    fn limit_is_bounded() {
        let with = |limit| PageParams {
            limit,
            cursor: None,
        };
        assert_eq!(with(None).limit().unwrap(), 50);
        assert_eq!(with(Some(200)).limit().unwrap(), 200);
        assert!(with(Some(0)).limit().is_err());
        assert!(with(Some(201)).limit().is_err());
    }

    #[test]
    fn garbage_cursor_is_rejected() {
        let params = PageParams {
            limit: None,
            cursor: Some("zz".to_owned()),
        };
        assert!(params.cursor().is_err());
    }
}
