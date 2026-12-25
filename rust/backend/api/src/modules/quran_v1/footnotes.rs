use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Response};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{Connection, Row};

use super::cache;
use super::dto::{Footnote, NoQuery, SurahFootnotes};
use super::error::{QPath, QQuery, QuranApiError, QuranErrorClass};
use crate::AppState;

const SIDECAR: &str = "footnotes/footnotes-2026-12.sqlite";

fn sidecar_path(translations_dir: &str) -> PathBuf {
    Path::new(translations_dir).with_file_name(SIDECAR)
}

async fn read_notes(
    path: &Path,
    translation_id: &str,
    surah: u16,
) -> Result<Vec<Footnote>, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .immutable(true);
    let mut connection = SqliteConnection::connect_with(&options).await?;
    let rows = sqlx::query(
        "SELECT ayah, marker, text FROM footnotes WHERE translation_id = ?1 AND surah = ?2 \
         ORDER BY ayah, CAST(marker AS INTEGER), marker",
    )
    .bind(translation_id)
    .bind(i64::from(surah))
    .fetch_all(&mut connection)
    .await?;
    connection.close().await?;
    rows.iter()
        .map(|row| {
            Ok(Footnote {
                ayah: row.try_get("ayah")?,
                marker: row.try_get("marker")?,
                text: row.try_get("text")?,
            })
        })
        .collect()
}

pub async fn surah_footnotes(
    State(state): State<AppState>,
    QPath((translation, surah)): QPath<(String, u16)>,
    QQuery(_): QQuery<NoQuery>,
    headers: HeaderMap,
) -> Result<Response<Body>, QuranApiError> {
    let id = state
        .translation_pool
        .parse_id(&translation)
        .ok_or_else(|| {
            QuranApiError::not_found(format!("unknown translation '{translation}'"))
                .classified(QuranErrorClass::UnknownSource)
        })?;
    if state.quran.meta().sura(surah).is_none() {
        return Err(QuranApiError::not_found(format!(
            "surah {surah} not found (valid 1..=114)"
        )));
    }
    let path = sidecar_path(&state.settings.quran.translations_dir);
    let (tag, cache_control, notes) = if path.is_file() {
        let notes = read_notes(&path, id.as_str(), surah)
            .await
            .map_err(|e| QuranApiError::internal(e.to_string()))?;
        ("footnotes-2026-12", cache::ARABIC_CACHE, notes)
    } else {
        ("footnotes-absent", cache::NO_STORE, Vec::new())
    };
    let body = SurahFootnotes {
        translation_id: id.as_str().to_string(),
        surah,
        notes,
    };
    Ok(cache::respond_cached(
        &body,
        tag,
        &format!("footnotes/{}/{surah}", id.as_str()),
        cache_control,
        cache::if_none_match(&headers),
    ))
}
