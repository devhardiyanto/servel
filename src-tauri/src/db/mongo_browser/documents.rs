use super::{unsupported, MAX_JSON};
use crate::db::types::{DbError, DbErrorKind, DbResult, MongoDiagnostic};
use mongodb::bson::{Bson, Document};
use serde::{ser::SerializeMap, Serialize, Serializer};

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

pub(super) fn document(input: &str) -> DbResult<Document> {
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

pub(super) fn query_document(input: &str, field: &str, production: bool) -> DbResult<Document> {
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

pub(super) fn extended(document: Document) -> DbResult<String> {
    serde_json::to_string_pretty(&OrderedDocument(&document))
        .map_err(|error| DbError::new(DbErrorKind::Other, error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::id;
    use mongodb::bson::doc;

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
