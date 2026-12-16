//! Bagian SQL khusus SQL Server: kelas nilai per tipe dan paging.

use super::ValueClass;

/// Kelas nilai dari tipe dasar SQL Server (huruf kecil).
pub fn classify(base: &str) -> ValueClass {
    match base {
        "tinyint" | "smallint" | "int" | "bigint" => ValueClass::Int,
        "bit" => ValueClass::Bool,
        "float" | "real" => ValueClass::Float,
        "char" | "varchar" | "nchar" | "nvarchar" | "text" | "ntext" | "sysname" => ValueClass::Text,
        "binary" | "varbinary" | "image" | "timestamp" | "rowversion" | "geometry" | "geography" | "hierarchyid" => ValueClass::Binary,
        _ => ValueClass::CastText,
    }
}

/// Ekspresi teks untuk tipe yang dibaca lewat CAST (tanggal, decimal, uniqueidentifier, xml).
pub fn cast_text(expr: &str) -> String {
    format!("CAST({} AS nvarchar(max))", expr)
}

/// Paging SQL Server: OFFSET/FETCH butuh ORDER BY.
pub fn page(has_order: bool, limit: u64, offset: u64) -> String {
    let order = if has_order { "" } else { " ORDER BY (SELECT NULL)" };
    format!("{} OFFSET {} ROWS FETCH NEXT {} ROWS ONLY", order, offset, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_map_to_value_classes() {
        assert_eq!(classify("nvarchar"), ValueClass::Text);
        assert_eq!(classify("bit"), ValueClass::Bool);
        assert_eq!(classify("datetime2"), ValueClass::CastText);
        assert_eq!(classify("varbinary"), ValueClass::Binary);
        assert_eq!(classify("bigint"), ValueClass::Int);
    }

    #[test]
    fn paging_adds_an_order_when_missing() {
        assert_eq!(page(false, 200, 0), " ORDER BY (SELECT NULL) OFFSET 0 ROWS FETCH NEXT 200 ROWS ONLY");
        assert_eq!(page(true, 50, 100), " OFFSET 100 ROWS FETCH NEXT 50 ROWS ONLY");
    }
}
