//! M50: product photos must be real images of a limited size, stored in our own bucket.
//! Cloudflare R2 is replaced by a local server.

use core_operations::handlers::product_images::{
    confirm_image_upload, get_presigned_upload_url, sync_product_images,
};
use core_operations::MyGRPCServices;
use proto::proto::core::{
    grpc_services_server::GrpcServices, ConfirmImageUploadRequest, GetPresignedUploadUrlRequest,
    SyncProductImageItem, SyncProductImagesRequest,
};
use sea_orm::{DatabaseBackend, DatabaseConnection, MockDatabase, TransactionTrait};
use tonic::{Code, Request};
use warp::Filter;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";

/// The files in the bucket: name, type they were uploaded with, and content.
const FILES: [(&str, &str, &[u8]); 7] = [
    ("photo.png", "image/png", PNG),
    ("photo.jpg", "image/jpeg", b"\xff\xd8\xff\xe0\0\x10JFIF\0"),
    ("photo.webp", "image/webp", b"RIFF\x24\0\0\0WEBPVP8 "),
    (
        "photo.avif",
        "image/avif",
        b"\0\0\0\x20ftypavif\0\0\0\0avifmif1",
    ),
    ("page.png", "image/png", b"<html><script>alert(1)</script>"),
    ("drawing.svg", "image/svg+xml", b"<svg xmlns='http://x'/>"),
    ("huge.png", "image/png", PNG),
];

/// Starts the bucket once; all tests use the same settings.
async fn bucket() {
    static STARTED: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    STARTED
        .get_or_init(|| async {
            let files = warp::path::tail().map(|path: warp::path::Tail| {
                let name = path.as_str().rsplit('/').next().unwrap_or_default();
                let Some((_, kind, content)) = FILES.iter().find(|file| file.0 == name) else {
                    return warp::http::Response::builder()
                        .status(404)
                        .body(vec![])
                        .unwrap();
                };
                let size = if name == "huge.png" {
                    11 * 1024 * 1024
                } else {
                    content.len()
                };
                warp::http::Response::builder()
                    .status(206)
                    .header("content-type", *kind)
                    .header(
                        "content-range",
                        format!("bytes 0-{}/{size}", content.len() - 1),
                    )
                    .body(content.to_vec())
                    .unwrap()
            });
            let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = port.local_addr().unwrap();
            drop(port);
            std::thread::spawn(move || {
                let runtime = tokio::runtime::Runtime::new().unwrap();
                runtime.block_on(warp::serve(files).run(address));
            });
            while tokio::net::TcpStream::connect(address).await.is_err() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            for (name, value) in [
                ("R2_ACCOUNT_ID", "test"),
                ("R2_ACCESS_KEY_ID", "test"),
                ("R2_SECRET_ACCESS_KEY", "test"),
                ("R2_BUCKET_NAME", "photos"),
                ("R2_PUBLIC_URL", "https://cdn.example.com"),
                ("R2_ENDPOINT", &format!("http://{address}")),
            ] {
                std::env::set_var(name, value);
            }
            std::env::remove_var("MAX_IMAGE_SIZE_MB");
        })
        .await;
}

fn no_answers() -> DatabaseConnection {
    MockDatabase::new(DatabaseBackend::MySql).into_connection()
}

async fn upload_url(content_type: &str, bytes: i64) -> Result<(String, String), tonic::Status> {
    let request = Request::new(GetPresignedUploadUrlRequest {
        product_id: 0,
        filename: "photo.html".into(),
        content_type: content_type.into(),
        content_length: bytes,
        display_order: None,
    });
    let answer = get_presigned_upload_url(&no_answers(), request).await?;
    let answer = answer.into_inner();
    Ok((answer.upload_url, answer.key))
}

#[tokio::test]
async fn m50_only_photos_of_a_sensible_size_can_be_uploaded() {
    bucket().await;
    for (kind, ending) in [
        ("image/jpeg", ".jpg"),
        ("image/png", ".png"),
        ("image/webp", ".webp"),
        ("image/avif", ".avif"),
    ] {
        let (url, key) = upload_url(kind, 10 * 1024 * 1024).await.unwrap();
        assert!(key.ends_with(ending), "{key}");
        // R2 refuses an upload whose signed headers differ.
        assert!(
            url.contains("X-Amz-SignedHeaders=content-length%3Bcontent-type%3Bhost"),
            "{url}"
        );
    }
    for kind in ["text/html", "image/svg+xml", "image/gif", "image/", ""] {
        let refused = upload_url(kind, 1000).await.unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{kind}");
    }
    for bytes in [-1, 0, 10 * 1024 * 1024 + 1] {
        let refused = upload_url("image/png", bytes).await.unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{bytes}");
    }
}

fn confirm(key: &str, url: Option<&str>) -> ConfirmImageUploadRequest {
    ConfirmImageUploadRequest {
        product_id: 5,
        key: key.into(),
        url: url.map(Into::into),
        alt_text: None,
        display_order: None,
    }
}

fn sync(key: Option<&str>, url: Option<&str>) -> SyncProductImagesRequest {
    SyncProductImagesRequest {
        product_id: 5,
        items: vec![SyncProductImageItem {
            image_id: None,
            key: key.map(Into::into),
            url: url.map(Into::into),
        }],
    }
}

#[tokio::test]
async fn m50_links_to_other_sites_are_not_saved() {
    bucket().await;
    let other = [
        "https://evil.example/photo.png",
        "https://cdn.example.com.evil.example/product/photo.png",
        "https://cdn.example.com/product/../../photo.png",
        "javascript:alert(1)",
    ];
    for url in other {
        let txn = no_answers().begin().await.unwrap();
        let refused = confirm_image_upload(&txn, Request::new(confirm("", Some(url))))
            .await
            .unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{url}");
        let refused = sync_product_images(&txn, Request::new(sync(None, Some(url))))
            .await
            .unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{url}");
    }
    for key in ["", "other/photo.png", "product/../photo.png"] {
        let txn = no_answers().begin().await.unwrap();
        let refused = sync_product_images(&txn, Request::new(sync(Some(key), None)))
            .await
            .unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{key}");
    }
}

/// The file itself is looked at before it is linked to a product.
#[tokio::test]
async fn m50_what_was_uploaded_is_checked() {
    bucket().await;
    // Without a database, a good photo gets as far as being saved and then fails.
    let service = MyGRPCServices::default();
    for (file, _, _) in FILES {
        let key = format!("product/{file}");
        let confirmed = service
            .confirm_image_upload(Request::new(confirm(&key, None)))
            .await
            .unwrap_err();
        let synced = service
            .sync_product_images(Request::new(sync(Some(&key), None)))
            .await
            .unwrap_err();
        let expected = if file.starts_with("photo.") {
            Code::Unavailable
        } else {
            Code::InvalidArgument
        };
        for status in [confirmed, synced] {
            assert_eq!(status.code(), expected, "{file}: {status:?}");
        }
    }
    let missing = service
        .confirm_image_upload(Request::new(confirm("product/missing.png", None)))
        .await
        .unwrap_err();
    assert_eq!(missing.code(), Code::FailedPrecondition, "{missing:?}");
}
