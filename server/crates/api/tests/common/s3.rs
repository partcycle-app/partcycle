//! A bucket with as much of the S3 API as the app uses, in memory.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

use api::strava_imports::Bucket;
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use time::{
    OffsetDateTime,
    format_description::well_known::{Rfc2822, Rfc3339},
    formatting::Formattable,
};

type Params = Query<HashMap<String, String>>;

/// When any object was stored: just now, as the app deletes old ones.
fn modified(format: &impl Formattable) -> String {
    OffsetDateTime::now_utc().format(format).unwrap()
}

#[derive(Default)]
struct Content {
    objects: BTreeMap<String, Vec<u8>>,
    /// Parts by upload id and part number.
    uploads: HashMap<String, BTreeMap<u32, Bytes>>,
    started: usize,
}

type Shared = Arc<Mutex<Content>>;

pub struct FakeS3 {
    content: Shared,
    endpoint: String,
}

impl FakeS3 {
    pub async fn start() -> Self {
        let content = Shared::default();
        let app = Router::new()
            .route("/bucket", get(list))
            .route(
                "/bucket/{*key}",
                get(read).put(put_part).post(post).delete(delete),
            )
            .layer(DefaultBodyLimit::disable())
            .with_state(content.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { content, endpoint }
    }

    pub fn bucket(&self) -> Bucket {
        Bucket::new("bucket", &self.endpoint, "auto", "id", "secret").unwrap()
    }

    /// Everything stored, by key.
    pub fn objects(&self) -> Vec<(String, Vec<u8>)> {
        let content = self.content.lock().unwrap();
        content.objects.clone().into_iter().collect()
    }

    /// Uploads neither completed nor aborted.
    pub fn unfinished(&self) -> usize {
        self.content.lock().unwrap().uploads.len()
    }

    /// Loses everything.
    pub fn clear(&self) {
        self.content.lock().unwrap().objects.clear();
    }
}

async fn list(State(content): State<Shared>, Query(params): Params) -> String {
    let content = content.lock().unwrap();
    let objects: Vec<String> = content
        .objects
        .iter()
        .filter(|(key, _)| key.starts_with(&params["prefix"]))
        .map(|(key, object)| {
            format!(
                "<Contents><Key>{key}</Key><Size>{}</Size><ETag>e</ETag>\
                 <LastModified>{}</LastModified></Contents>",
                object.len(),
                modified(&Rfc3339)
            )
        })
        .collect();
    format!(
        "<ListBucketResult><IsTruncated>false</IsTruncated>{}</ListBucketResult>",
        objects.concat()
    )
}

/// Answers `HEAD` too.
async fn read(
    State(content): State<Shared>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Response {
    let content = content.lock().unwrap();
    let Some(object) = content.objects.get(&key) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let modified = modified(&Rfc2822);
    let meta = [
        (header::ETAG, "e"),
        (header::LAST_MODIFIED, modified.as_str()),
    ];
    let Some(range) = headers.get(header::RANGE) else {
        return (meta, object.clone()).into_response();
    };
    let range = range.to_str().unwrap().strip_prefix("bytes=").unwrap();
    let (first, last) = range.split_once('-').unwrap();
    let (first, last): (usize, usize) = (first.parse().unwrap(), last.parse().unwrap());
    let part = object[first..=last].to_vec();
    let range = format!("bytes {first}-{last}/{}", object.len());
    (
        StatusCode::PARTIAL_CONTENT,
        meta,
        [(header::CONTENT_RANGE, range)],
        part,
    )
        .into_response()
}

async fn put_part(
    State(content): State<Shared>,
    Query(params): Params,
    body: Bytes,
) -> impl IntoResponse {
    let number = params["partNumber"].parse().unwrap();
    let mut content = content.lock().unwrap();
    let upload = content.uploads.get_mut(&params["uploadId"]).unwrap();
    upload.insert(number, body);
    [(header::ETAG, "e")]
}

/// Starts or completes an upload in parts.
async fn post(
    State(content): State<Shared>,
    Path(key): Path<String>,
    Query(params): Params,
) -> String {
    let mut content = content.lock().unwrap();
    let Some(id) = params.get("uploadId") else {
        content.started += 1;
        let id = content.started.to_string();
        content.uploads.insert(id.clone(), BTreeMap::new());
        return format!(
            "<InitiateMultipartUploadResult><UploadId>{id}</UploadId></InitiateMultipartUploadResult>"
        );
    };
    let parts: Vec<_> = content.uploads.remove(id).unwrap().into_values().collect();
    content.objects.insert(key, parts.concat());
    "<CompleteMultipartUploadResult><ETag>e</ETag></CompleteMultipartUploadResult>".to_owned()
}

/// Deletes an object or aborts an upload.
async fn delete(
    State(content): State<Shared>,
    Path(key): Path<String>,
    Query(params): Params,
) -> StatusCode {
    let mut content = content.lock().unwrap();
    match params.get("uploadId") {
        Some(id) => drop(content.uploads.remove(id)),
        None => drop(content.objects.remove(&key)),
    }
    StatusCode::NO_CONTENT
}
