//! What may be saved as a product photo: a real image of a limited size, in our own bucket.

use super::r2_client::build_r2_client;
use proto::proto::core::{ConfirmImageUploadRequest, SyncProductImagesRequest};
use tonic::Status;

/// Accepted types, each with the file ending its photos get.
const PHOTO_TYPES: [(&str, &str); 4] = [
    ("image/jpeg", "jpg"),
    ("image/png", "png"),
    ("image/webp", "webp"),
    ("image/avif", "avif"),
];
const DEFAULT_MAX_SIZE_MB: i64 = 10;

fn max_size_mb() -> i64 {
    std::env::var("MAX_IMAGE_SIZE_MB")
        .ok()
        .and_then(|mb| mb.trim().parse().ok())
        .filter(|mb| (1..=100).contains(mb))
        .unwrap_or(DEFAULT_MAX_SIZE_MB)
}

#[allow(clippy::result_large_err)]
fn check_size(bytes: i64) -> Result<(), Status> {
    let max = max_size_mb();
    if (1..=max * 1024 * 1024).contains(&bytes) {
        return Ok(());
    }
    Err(Status::invalid_argument(format!(
        "A product photo must not be empty or larger than {max} MB"
    )))
}

/// Checks what the browser says it will upload, and returns the file ending to store it under.
#[allow(clippy::result_large_err)]
pub(super) fn check_announced(content_type: &str, bytes: i64) -> Result<&'static str, Status> {
    let (_, ending) = PHOTO_TYPES
        .iter()
        .find(|(name, _)| *name == content_type)
        .ok_or_else(wrong_type)?;
    check_size(bytes)?;
    Ok(ending)
}

fn wrong_type() -> Status {
    Status::invalid_argument("A product photo must be a JPEG, PNG, WebP or AVIF image")
}

fn public_base() -> String {
    std::env::var("R2_PUBLIC_URL")
        .unwrap_or_else(|_| "https://images.example.com".to_string())
        .trim_end_matches('/')
        .to_string()
}

pub(super) fn public_url(key: &str) -> String {
    format!("{}/{key}", public_base())
}

/// The name in our bucket of a photo given by that name or by its public link.
#[allow(clippy::result_large_err)]
pub(super) fn photo_key(key: Option<&str>, url: Option<&str>) -> Result<String, Status> {
    let base = public_base();
    let name = match url {
        Some(url) => url
            .strip_prefix(&base)
            .and_then(|rest| rest.strip_prefix('/')),
        None => key,
    };
    name.filter(|name| {
        name.starts_with("product/")
            && !name.contains("..")
            && name
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || b"/_-.".contains(&ch))
    })
    .map(str::to_string)
    .ok_or_else(|| Status::invalid_argument("This is not one of the shop's uploaded photos"))
}

/// Recognises the accepted formats by how the file starts, whatever its name or type says.
fn looks_like_a_photo(start: &[u8]) -> bool {
    start.starts_with(b"\xff\xd8\xff")
        || start.starts_with(b"\x89PNG\r\n\x1a\n")
        || (start.starts_with(b"RIFF") && start.get(8..12) == Some(b"WEBP"))
        || (start.get(4..8) == Some(b"ftyp")
            && start[8..]
                .chunks(4)
                .any(|brand| brand == b"avif" || brand == b"avis"))
}

/// Looks at the stored file. The upload link already limits type and size, but not the content.
pub(crate) async fn check_stored_photo(key: &str) -> Result<(), Status> {
    let (client, bucket, _) =
        build_r2_client().ok_or_else(|| Status::failed_precondition("R2 is not configured"))?;
    let unreadable = |reason: String| {
        log::warn!("Could not check the uploaded photo {key}: {reason}");
        Status::failed_precondition("Could not verify an uploaded photo in R2")
    };
    let file = client
        .get_object()
        .bucket(bucket)
        .key(key)
        .range("bytes=0-31")
        .send()
        .await
        .map_err(|e| unreadable(e.to_string()))?;
    let size = file
        .content_range()
        .and_then(|range| range.rsplit('/').next())
        .and_then(|total| total.parse().ok())
        .ok_or_else(|| unreadable("its size is missing".to_string()))?;
    check_size(size)?;
    let known_type = PHOTO_TYPES
        .iter()
        .any(|(name, _)| file.content_type() == Some(name));
    let start = file
        .body
        .collect()
        .await
        .map_err(|e| unreadable(e.to_string()))?
        .into_bytes();
    if !known_type || !looks_like_a_photo(&start) {
        return Err(wrong_type());
    }
    Ok(())
}

/// Call before opening a transaction, so that slow photo storage does not hold the database.
pub(crate) async fn check_confirmed_photo(
    request: &ConfirmImageUploadRequest,
) -> Result<(), Status> {
    let key = photo_key(Some(&request.key), request.url.as_deref())?;
    check_stored_photo(&key).await
}

/// See [`check_confirmed_photo`]. Photos that are already linked are not looked at again.
pub(crate) async fn check_new_photos(request: &SyncProductImagesRequest) -> Result<(), Status> {
    for item in request.items.iter().filter(|item| item.image_id.is_none()) {
        let key = photo_key(item.key.as_deref(), item.url.as_deref())?;
        check_stored_photo(&key).await?;
    }
    Ok(())
}
