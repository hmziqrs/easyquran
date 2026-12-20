use crate::AppState;

pub async fn database_ok(state: &AppState) -> bool {
    state.sea_db.ping().await.is_ok()
}
