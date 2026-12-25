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
/// CAST biasa membuang detik dari `datetime` dan dua desimal dari `money`.
pub fn cast_text(expr: &str, base: &str) -> String {
    match base {
        "datetime" | "smalldatetime" => format!("CONVERT(nvarchar(max), {expr}, 126)"),
        "money" | "smallmoney" => format!("CONVERT(nvarchar(max), {expr}, 2)"),
        _ => format!("CAST({expr} AS nvarchar(max))"),
    }
}

/// `datetime` membaca `2026-03-04 10:20` menurut bahasa login (bisa menjadi
/// 3 April); bentuk dengan `T`, atau tanggal tanpa tanda hubung, selalu tetap.
pub fn write_text(base: &str, value: String) -> String {
    let b = value.as_bytes();
    let date = b.len() >= 10 && b[..10].iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() });
    if !date || !matches!(base, "datetime" | "smalldatetime") { return value; }
    match b.get(10) {
        None => value.replace('-', ""),
        Some(b' ') if b.get(11).is_some_and(u8::is_ascii_digit) => format!("{}T{}", &value[..10], &value[11..]),
        _ => value,
    }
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
    fn dates_and_money_keep_their_precision() {
        assert_eq!(cast_text("t.[d]", "datetime"), "CONVERT(nvarchar(max), t.[d], 126)");
        assert_eq!(cast_text("t.[d]", "money"), "CONVERT(nvarchar(max), t.[d], 2)");
        assert_eq!(cast_text("t.[d]", "datetime2"), "CAST(t.[d] AS nvarchar(max))");
        assert_eq!(write_text("datetime", "2026-03-04 10:20:30".into()), "2026-03-04T10:20:30");
        assert_eq!(write_text("smalldatetime", "2026-03-04".into()), "20260304");
        assert_eq!(write_text("datetime2", "2026-03-04 10:20:30".into()), "2026-03-04 10:20:30");
        assert_eq!(write_text("datetime", "é026-03-04 1".into()), "é026-03-04 1");
    }

    #[test]
    fn paging_adds_an_order_when_missing() {
        assert_eq!(page(false, 200, 0), " ORDER BY (SELECT NULL) OFFSET 0 ROWS FETCH NEXT 200 ROWS ONLY");
        assert_eq!(page(true, 50, 100), " OFFSET 100 ROWS FETCH NEXT 50 ROWS ONLY");
    }
}
