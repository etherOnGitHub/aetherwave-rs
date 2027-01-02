use aetherwave_frontend::Profile;
use axum::{
    Router,
    extract::Request,
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use leptos::prelude::LeptosOptions;
use leptos_axum::render_app_to_stream;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

#[derive(serde::Deserialize)]
pub(super) struct PrivateSite {
    digest: String,
    profile: Profile,
}

// A deployment may inject the JSON as a secret. Missing configuration disables the route.
pub(super) fn load() -> Option<PrivateSite> {
    let json = std::env::var("AETHERWAVE_PRIVATE_JSON")
        .ok()
        .or_else(|| std::fs::read_to_string(".env.profile.json").ok())?;
    serde_json::from_str(&json)
        .map_err(|_| tracing::warn!("Invalid private profile configuration"))
        .ok()
}

pub(super) fn routes(options: LeptosOptions, config: Option<PrivateSite>) -> Router {
    let Some(PrivateSite { digest, profile }) = config else {
        return Router::new();
    };
    let render =
        render_app_to_stream(move || crate::shell::shell(options.clone(), Some(profile.clone())));
    // Check the bearer link before the renderer or hydration data can run.
    Router::new()
        .route("/access/{key}/", get(render))
        .route(
            "/access/{key}/portrait.jpg",
            get(|| async {
                match tokio::fs::read(".env.portrait.jpg").await {
                    Ok(bytes) => ([("content-type", "image/jpeg")], bytes).into_response(),
                    Err(_) => StatusCode::NOT_FOUND.into_response(),
                }
            }),
        )
        .route_layer(middleware::from_fn(move |request: Request, next: Next| {
            let key = request.uri().path().split('/').nth(2).unwrap_or_default();
            let valid = key.len() == 64
                && key.bytes().all(|b| b.is_ascii_hexdigit())
                && bool::from(
                    format!("{:x}", Sha256::digest(key.as_bytes()))
                        .as_bytes()
                        .ct_eq(digest.as_bytes()),
                );
            async move {
                let mut response: Response = if valid {
                    next.run(request).await
                } else {
                    StatusCode::NOT_FOUND.into_response()
                };
                for (name, value) in [
                    ("cache-control", "private, no-store"),
                    ("referrer-policy", "no-referrer"),
                    ("x-robots-tag", "noindex, nofollow, noarchive"),
                ] {
                    response.headers_mut().insert(name, value.parse().unwrap());
                }
                response
            }
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn private_profile_stays_out_of_public_html() {
        let _ = any_spawner::Executor::init_tokio();
        let options = LeptosOptions::builder().output_name("aetherwave").build();
        let key = "a".repeat(64);
        let config = PrivateSite {
            digest: format!("{:x}", Sha256::digest(key.as_bytes())),
            profile: Profile {
                name: "Private Tester".into(),
                role: "PRIVATE ROLE".into(),
                work: "testing & QA".into(),
                interests: "sound".into(),
                contact: "private contact".into(),
            },
        };
        let public = crate::create_app(options.clone());
        let private = routes(options, Some(config));
        for (app, path, status, personal) in [
            (&public, "/".to_string(), 200, false),
            (&public, "/portrait.jpg".into(), 404, false),
            (&private, format!("/access/{}/", "b".repeat(64)), 404, false),
            (
                &private,
                format!("/access/{}/portrait.jpg", "b".repeat(64)),
                404,
                false,
            ),
            (&private, format!("/access/{key}/"), 200, true),
        ] {
            let response = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), status);
            if personal {
                assert_eq!(response.headers()["cache-control"], "private, no-store");
                assert_eq!(response.headers()["referrer-policy"], "no-referrer");
            }
            let body = String::from_utf8(
                to_bytes(response.into_body(), 1_000_000)
                    .await
                    .unwrap()
                    .to_vec(),
            )
            .unwrap();
            assert_eq!(body.contains("PRIVATE ROLE"), personal);
            assert_eq!(body.contains("portrait.jpg"), personal);
            assert_eq!(body.contains("data-profile="), personal);
            assert!(!body.contains(&key));
            assert_eq!(body.contains("infrared"), status == 200);
        }
    }
}
