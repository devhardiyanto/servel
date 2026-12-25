use super::{check_write, read, session, DbState};
use crate::db::{mongo_browser as mongo, redis_browser as redis, types::*};
use tauri::{AppHandle, State};

fn authorize(app: &AppHandle, state: &DbState, id: &str) -> DbResult<()> {
    check_write(app, state, id)
}

#[tauri::command]
pub async fn db_redis_scan(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    cursor: String,
    pattern: String,
) -> DbResult<RedisScan> {
    read(&app, &state, &id, |session| {
        let (cursor, pattern) = (&cursor, &pattern);
        async move { redis::scan(&session, cursor, pattern).await }
    })
    .await
}

#[tauri::command]
pub async fn db_redis_value(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    token: String,
) -> DbResult<RedisKeyValue> {
    read(&app, &state, &id, |session| {
        let token = &token;
        async move { redis::value(&session, token).await }
    })
    .await
}

#[tauri::command]
pub async fn db_redis_expiry(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    token: String,
    seconds: Option<u32>,
) -> DbResult<()> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    redis::expiry(&session, &token, seconds).await
}

#[tauri::command]
pub async fn db_redis_delete(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    tokens: Vec<String>,
) -> DbResult<u64> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    redis::delete(&session, &tokens).await
}

/// Tambah key baru; key yang sudah ada tidak ditimpa. Hasil: token key.
#[tauri::command]
pub async fn db_redis_add(app: AppHandle, state: State<'_, DbState>, id: String, key: RedisNewKey) -> DbResult<String> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    redis::add(&session, &key).await
}

#[tauri::command]
pub async fn db_redis_field(app: AppHandle, state: State<'_, DbState>, id: String, token: String, field: String, value: String) -> DbResult<()> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    redis::set_field(&session, &token, &field, &value).await
}

#[tauri::command]
pub async fn db_redis_rename(app: AppHandle, state: State<'_, DbState>, id: String, token: String, name: String) -> DbResult<String> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    redis::rename(&session, &token, &name).await
}

/// Kosongkan satu database. `database` harus sama dengan database sesi ini.
#[tauri::command]
pub async fn db_redis_flush(app: AppHandle, state: State<'_, DbState>, id: String, database: u32) -> DbResult<()> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    redis::flush(&session, database).await
}

#[tauri::command]
pub async fn db_redis_console(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    input: String,
) -> DbResult<serde_json::Value> {
    let request = redis::console_command(&input)?;
    if request.writes {
        authorize(&app, &state, &id)?;
    }
    let session = session(&app, &state, &id).await?;
    if request.writes {
        authorize(&app, &state, &id)?;
    }
    redis::console(&session, request).await
}

#[tauri::command]
pub fn db_mongo_validate(input: String) -> Option<MongoDiagnostic> {
    mongo::validate(&input)
}

#[tauri::command]
pub fn db_mongo_format(input: String) -> DbResult<String> {
    mongo::format_document(&input)
}

#[tauri::command]
pub async fn db_mongo_find(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    target: MongoCollection,
    request: MongoFind,
) -> DbResult<MongoPage> {
    mongo::find(session(&app, &state, &id).await?.as_ref(), &target, request).await
}

#[tauri::command]
pub async fn db_mongo_get(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    target: MongoCollection,
    key: String,
) -> DbResult<String> {
    mongo::get(session(&app, &state, &id).await?.as_ref(), &target, &key).await
}

#[tauri::command]
pub async fn db_mongo_save(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    target: MongoCollection,
    original: Option<String>,
    input: String,
) -> DbResult<()> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    mongo::save(&session, &target, original.as_deref(), &input).await
}

#[tauri::command]
pub async fn db_mongo_delete(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    target: MongoCollection,
    key: String,
) -> DbResult<()> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    mongo::delete(&session, &target, &key).await
}

#[tauri::command]
pub async fn db_mongo_indexes(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    target: MongoCollection,
) -> DbResult<Vec<String>> {
    mongo::indexes(session(&app, &state, &id).await?.as_ref(), &target).await
}

#[tauri::command]
pub async fn db_mongo_create_index(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    target: MongoCollection,
    request: MongoIndexInput,
) -> DbResult<()> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    mongo::create_index(&session, &target, request).await
}

#[tauri::command]
pub async fn db_mongo_drop_index(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    target: MongoCollection,
    name: String,
) -> DbResult<()> {
    authorize(&app, &state, &id)?;
    let session = session(&app, &state, &id).await?;
    authorize(&app, &state, &id)?;
    mongo::drop_index(&session, &target, &name).await
}

#[tauri::command]
pub async fn db_mongo_validation(
    app: AppHandle,
    state: State<'_, DbState>,
    id: String,
    target: MongoCollection,
) -> DbResult<MongoValidation> {
    mongo::validation(session(&app, &state, &id).await?.as_ref(), &target).await
}
