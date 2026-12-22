//! Collection browsing and writes using BSON values and MongoDB's typed driver.
use super::{
    errors::from_detail,
    redis_browser::unsupported,
    session::{Pool, Session},
    types::*,
};
use futures_util::{stream, StreamExt, TryStreamExt};
use mongodb::{
    bson::{doc, Bson, Document},
    options::IndexOptions,
    Client, Collection, IndexModel,
};
use std::time::Duration;

const MAX_TIME: Duration = Duration::from_secs(10);
const MAX_JSON: usize = 32 * 1024 * 1024;

fn mongo_error(error: mongodb::error::Error) -> DbError {
    from_detail(error.to_string())
}

fn client(session: &Session) -> DbResult<&Client> {
    match &session.pool {
        Pool::Mongo(client) => Ok(client),
        _ => Err(unsupported("Choose a MongoDB connection.")),
    }
}

fn collection(session: &Session, target: &MongoCollection) -> DbResult<Collection<Document>> {
    if target.database.is_empty() || target.name.is_empty() {
        return Err(unsupported("Choose a MongoDB collection."));
    }
    Ok(client(session)?
        .database(&target.database)
        .collection(&target.name))
}

mod documents;
use documents::{document, extended, query_document};
pub use documents::{format_document, validate};

fn node(
    kind: NodeKind,
    path: Vec<String>,
    name: String,
    detail: Option<String>,
    has_children: bool,
) -> TreeNode {
    TreeNode {
        path,
        name,
        kind,
        detail,
        has_children,
    }
}

pub async fn tree(session: &Session, path: &[String]) -> DbResult<Vec<TreeNode>> {
    let client = client(session)?;
    match path {
        [] => {
            let mut names = client.list_database_names().await.map_err(mongo_error)?;
            names.sort_by_key(|name| (name != &session.conn.database, name.clone()));
            Ok(names
                .into_iter()
                .map(|name| node(NodeKind::Database, vec![name.clone()], name, None, true))
                .collect())
        }
        [name] => {
            let database = client.database(name);
            let mut names = database
                .list_collection_names()
                .await
                .map_err(mongo_error)?;
            names.retain(|name| !name.starts_with("system."));
            names.sort();
            Ok(stream::iter(names)
                .map(|collection| {
                    let database = database.clone();
                    let db = name.clone();
                    async move {
                        let count = database
                            .collection::<Document>(&collection)
                            .estimated_document_count()
                            .max_time(MAX_TIME)
                            .await
                            .ok();
                        node(
                            NodeKind::Collection,
                            vec![db, collection.clone()],
                            collection,
                            count.map(|count| format!("~{count}")),
                            false,
                        )
                    }
                })
                .buffered(8)
                .collect()
                .await)
        }
        _ => Ok(Vec::new()),
    }
}

pub async fn find(
    session: &Session,
    target: &MongoCollection,
    request: MongoFind,
) -> DbResult<MongoPage> {
    let collection = collection(session, target)?;
    let production = session.conn.production;
    let filter = query_document(&request.filter, "Filter", production)?;
    let sort = query_document(&request.sort, "Sort", production)?;
    let projection = query_document(&request.projection, "Projection", production)?;
    let limit = request.limit.clamp(1, 500) as usize;
    let started = std::time::Instant::now();
    let counted = filter.clone();
    let mut action = collection
        .find(filter)
        .max_time(MAX_TIME)
        .skip(u64::from(request.offset))
        .limit((limit + 1) as i64);
    if !sort.is_empty() {
        action = action.sort(sort);
    }
    if !projection.is_empty() {
        action = action.projection(projection);
    }
    let mut cursor = action.await.map_err(mongo_error)?;
    let mut documents = Vec::new();
    let mut bytes = 0;
    let mut has_more = false;
    while let Some(next) = cursor.try_next().await.map_err(mongo_error)? {
        if documents.len() == limit {
            has_more = true;
            break;
        }
        let document = extended(next)?;
        bytes += document.len();
        if bytes > MAX_JSON {
            return Err(unsupported(
                "The result is too large. Lower the limit or use a projection.",
            ));
        }
        documents.push(document);
    }
    let ms = started.elapsed().as_millis() as u64;
    // Halaman terakhir sudah menunjukkan jumlahnya tanpa query tambahan.
    let total = if !has_more && !documents.is_empty() {
        Some(u64::from(request.offset) + documents.len() as u64)
    } else {
        count(&collection, counted).await
    };
    Ok(MongoPage { documents, has_more, total, ms })
}

const COUNT_CAP: u64 = 100_000;

/// Hitung sampai batas; gagal atau terlalu banyak berarti `None`, bukan error.
async fn count(collection: &mongodb::Collection<Document>, filter: Document) -> Option<u64> {
    let limit = std::time::Duration::from_secs(2);
    if filter.is_empty() {
        return collection.estimated_document_count().max_time(limit).await.ok();
    }
    let n = collection.count_documents(filter).limit(COUNT_CAP + 1).max_time(limit).await.ok()?;
    (n <= COUNT_CAP).then_some(n)
}

fn id(input: &str) -> DbResult<Bson> {
    document(input)?
        .remove("_id")
        .ok_or_else(|| unsupported("The document needs an _id. Include it in the projection."))
}

pub async fn get(session: &Session, target: &MongoCollection, key: &str) -> DbResult<String> {
    let filter = doc! { "_id": { "$eq": id(key)? } };
    let result = collection(session, target)?
        .find_one(filter)
        .max_time(MAX_TIME)
        .await
        .map_err(mongo_error)?;
    extended(
        result.ok_or_else(|| {
            DbError::new(DbErrorKind::NotFound, "This document no longer exists.")
        })?,
    )
}

fn writable(session: &Session, target: &MongoCollection) -> DbResult<Collection<Document>> {
    if target.name.starts_with("system.") {
        return Err(unsupported("System collections are read-only in Kova."));
    }
    collection(session, target)
}

pub async fn save(
    session: &Session,
    target: &MongoCollection,
    original: Option<&str>,
    input: &str,
) -> DbResult<()> {
    let collection = writable(session, target)?;
    let replacement = document(input)?;
    if let Some(original) = original {
        let original = document(original)?;
        let key = original
            .get("_id")
            .ok_or_else(|| unsupported("The original document has no _id."))?;
        if replacement.get("_id") != Some(key) {
            return Err(unsupported(
                "Keep the original _id when editing a document.",
            ));
        }
        // Compare the full original document with MongoDB's server-side value;
        // $literal keeps stored field names and operators out of the expression.
        let filter = doc! { "_id": { "$eq": key.clone() }, "$expr": { "$eq": [
            "$$ROOT", { "$literal": original },
        ] } };
        let result = collection
            .replace_one(filter, replacement)
            .await
            .map_err(mongo_error)?;
        if result.matched_count == 0 {
            return Err(DbError::new(
                DbErrorKind::NotFound,
                "The document changed or was removed. Reload it before saving.",
            ));
        }
    } else {
        collection
            .insert_one(replacement)
            .await
            .map_err(mongo_error)?;
    }
    Ok(())
}

pub async fn delete(session: &Session, target: &MongoCollection, key: &str) -> DbResult<()> {
    let filter = doc! { "_id": { "$eq": id(key)? } };
    let result = writable(session, target)?
        .delete_one(filter)
        .await
        .map_err(mongo_error)?;
    if result.deleted_count == 0 {
        return Err(DbError::new(
            DbErrorKind::NotFound,
            "This document no longer exists.",
        ));
    }
    Ok(())
}

pub async fn indexes(session: &Session, target: &MongoCollection) -> DbResult<Vec<String>> {
    let collection = collection(session, target)?;
    let mut cursor = collection.list_indexes().await.map_err(mongo_error)?;
    let mut indexes = Vec::new();
    while let Some(index) = cursor.try_next().await.map_err(mongo_error)? {
        let document = mongodb::bson::serialize_to_document(&index)
            .map_err(|error| DbError::new(DbErrorKind::Other, error.to_string()))?;
        indexes.push(extended(document)?);
    }
    Ok(indexes)
}

pub async fn create_index(
    session: &Session,
    target: &MongoCollection,
    request: MongoIndexInput,
) -> DbResult<()> {
    let keys = document(&request.keys)?;
    if keys.is_empty() {
        return Err(unsupported("Enter at least one index key."));
    }
    let name = request.name.trim();
    let options = IndexOptions::builder()
        .name((!name.is_empty()).then(|| name.to_owned()))
        .unique(request.unique.then_some(true))
        .build();
    writable(session, target)?
        .create_index(IndexModel::builder().keys(keys).options(options).build())
        .await
        .map_err(mongo_error)?;
    Ok(())
}

pub async fn drop_index(session: &Session, target: &MongoCollection, name: &str) -> DbResult<()> {
    if matches!(name, "" | "*" | "_id_") {
        return Err(unsupported("Choose a single index other than _id_."));
    }
    writable(session, target)?
        .drop_index(name)
        .await
        .map_err(mongo_error)
}

pub async fn validation(session: &Session, target: &MongoCollection) -> DbResult<MongoValidation> {
    let database = client(session)?.database(&target.database);
    let mut cursor = database
        .list_collections()
        .filter(doc! { "name": &target.name })
        .await
        .map_err(mongo_error)?;
    let spec = cursor
        .try_next()
        .await
        .map_err(mongo_error)?
        .ok_or_else(|| DbError::new(DbErrorKind::NotFound, "This collection no longer exists."))?;
    let options = mongodb::bson::serialize_to_document(&spec.options)
        .map_err(|error| DbError::new(DbErrorKind::Other, error.to_string()))?;
    Ok(MongoValidation {
        validator: extended(
            options
                .get_document("validator")
                .cloned()
                .unwrap_or_default(),
        )?,
        level: options
            .get_str("validationLevel")
            .unwrap_or("strict")
            .into(),
        action: options
            .get_str("validationAction")
            .unwrap_or("error")
            .into(),
    })
}
