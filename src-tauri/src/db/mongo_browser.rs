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
use serde::{ser::SerializeMap, Serialize, Serializer};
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

fn diagnostic(message: impl Into<String>, line: usize, column: usize) -> MongoDiagnostic {
    MongoDiagnostic {
        message: message.into(),
        line: line.max(1),
        column: column.max(1),
    }
}

fn parse(input: &str) -> Result<Document, MongoDiagnostic> {
    if input.len() > MAX_JSON {
        return Err(diagnostic("The JSON document is too large.", 1, 1));
    }
    serde_json::from_str(input)
        .map_err(|error| diagnostic(error.to_string(), error.line(), error.column()))
}

pub fn validate(input: &str) -> Option<MongoDiagnostic> {
    parse(input).err()
}

fn document(input: &str) -> DbResult<Document> {
    parse(input).map_err(|error| {
        DbError::new(
            DbErrorKind::Sql,
            format!(
                "Line {}, column {}: {}",
                error.line, error.column, error.message
            ),
        )
    })
}

pub fn format_document(input: &str) -> DbResult<String> {
    extended(document(input)?)
}

fn script_operator(document: &Document) -> Option<&'static str> {
    fn in_value(value: &Bson) -> Option<&'static str> {
        match value {
            Bson::Document(document) => script_operator(document),
            Bson::Array(values) => values.iter().find_map(in_value),
            Bson::JavaScriptCodeWithScope(code) => script_operator(&code.scope),
            _ => None,
        }
    }

    document.iter().find_map(|(key, value)| match key.as_str() {
        "$where" => Some("$where"),
        "$function" => Some("$function"),
        "$accumulator" => Some("$accumulator"),
        _ => in_value(value),
    })
}

fn query_document(input: &str, field: &str, production: bool) -> DbResult<Document> {
    if input.trim().is_empty() {
        return Ok(Document::new());
    }
    let document = document(input)?;
    if production {
        if let Some(operator) = script_operator(&document) {
            return Err(unsupported(&format!(
                "{field} uses {operator}, which is disabled on production connections. Remove the operator and try again."
            )));
        }
    }
    Ok(document)
}

// BSON document order is significant for compound sort/index keys and for
// comparing the saved snapshot. Serialize the documents directly instead of
// routing objects through the application's sorted serde_json::Value maps.
struct OrderedDocument<'a>(&'a Document);

impl Serialize for OrderedDocument<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in self.0 {
            map.serialize_entry(key, &Canonical(value))?;
        }
        map.end()
    }
}

struct Canonical<'a>(&'a Bson);

impl Serialize for Canonical<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Bson::Document(document) => OrderedDocument(document).serialize(serializer),
            Bson::Array(array) => serializer.collect_seq(array.iter().map(Canonical)),
            Bson::JavaScriptCodeWithScope(script) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("$code", &script.code)?;
                map.serialize_entry("$scope", &OrderedDocument(&script.scope))?;
                map.end()
            }
            value => value.clone().into_canonical_extjson().serialize(serializer),
        }
    }
}

fn extended(document: Document) -> DbResult<String> {
    serde_json::to_string_pretty(&OrderedDocument(&document))
        .map_err(|error| DbError::new(DbErrorKind::Other, error.to_string()))
}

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
    while let Some(next) = cursor.try_next().await.map_err(mongo_error)? {
        if documents.len() == limit {
            return Ok(MongoPage {
                documents,
                has_more: true,
            });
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
    Ok(MongoPage {
        documents,
        has_more: false,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produksi_menolak_operator_skrip_di_semua_bagian_query() {
        for field in ["Filter", "Projection", "Sort"] {
            for operator in ["$where", "$function", "$accumulator"] {
                let input = format!(r#"{{"{operator}": null}}"#);
                let error = query_document(&input, field, true).unwrap_err();
                assert_eq!(error.kind, DbErrorKind::Unsupported);
                assert!(error.message.starts_with(&format!("{field} uses {operator}")));
                assert!(query_document(&input, field, false).is_ok());
            }
        }
    }

    #[test]
    fn produksi_memeriksa_object_dan_array_tanpa_menolak_nilai_teks() {
        let nested = r#"{"$or":[{"priority":{"$gte":2}},{"$expr":{"\u0024function":null}}]}"#;
        let error = query_document(nested, "Filter", true).unwrap_err();
        assert!(error.message.contains("$function"));
        assert!(query_document(r#"{"status":{"$in":["$where","$function","$accumulator"]}}"#, "Filter", true).is_ok());
        assert!(query_document(r#"{"created_at":-1}"#, "Sort", true).is_ok());
        assert!(query_document(" ", "Projection", true).unwrap().is_empty());
    }

    #[test]
    fn json_menyebutkan_baris_dan_kolom_yang_salah() {
        let error = validate("{\n  \"name\": \"contoh\"\n  \"score\": 2\n}").unwrap();
        assert_eq!((error.line, error.column), (3, 3));
        assert!(validate("[]").is_some());
    }

    #[test]
    fn extended_json_menjaga_jenis_id_dan_urutan_sort() {
        let document = doc! { "_id": mongodb::bson::oid::ObjectId::new(), "z": i64::MAX, "a": [{"z": 1, "a": 2}] };
        let restored = parse(&extended(document.clone()).unwrap()).unwrap();
        assert_eq!(document, restored);
        assert_eq!(restored.keys().collect::<Vec<_>>(), ["_id", "z", "a"]);
        assert_eq!(
            restored.get_array("a").unwrap()[0]
                .as_document()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            ["z", "a"]
        );
        assert_eq!(
            parse(r#"{"z": -1, "a": 1}"#)
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            ["z", "a"]
        );
    }

    #[test]
    fn id_yang_berisi_operator_tetap_nilainya_sendiri() {
        assert_eq!(
            id(r#"{"_id":{"$ne":null}}"#).unwrap(),
            Bson::Document(doc! {"$ne": null})
        );
    }
}
