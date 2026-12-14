use super::*;
use axum::{body::Body, http::Request};
use tower::ServiceExt;

#[tokio::test]
async fn rutas_sociales_rechazan_sesion_ausente() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://test:test@127.0.0.1/test")
        .unwrap();
    let state = State::new(pool, "secreto de prueba suficientemente largo".into());
    let app = Router::new()
        .merge(routes(state.clone()))
        .merge(crate::auth::routes(state.clone()))
        .merge(crate::grupos::routes(state));
    for uri in ["/usuarios?usuario=ana", "/amistades", "/grupos"] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{uri}");
    }
}
