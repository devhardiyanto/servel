//! Encoding file teks (MVP 1): UTF-8, UTF-16 LE/BE dengan BOM, Windows-1252,
//! ISO 8859-1, dan beberapa encoding lain lewat `encoding_rs`.
//!
//! Tanpa BOM: dibaca sebagai UTF-8 bila valid, selain itu Windows-1252
//! (pilihan paling umum untuk file lama di Windows). Pengguna bisa memilih
//! encoding lain lewat "Reopen with encoding".

/// Encoding yang ditawarkan di palet: (label, nama tampilan).
pub const ENCODINGS: [(&str, &str); 9] = [
    ("utf-8", "UTF-8"),
    ("utf-16le", "UTF-16 LE"),
    ("utf-16be", "UTF-16 BE"),
    ("windows-1252", "Western (Windows 1252)"),
    ("iso-8859-1", "Western (ISO 8859-1)"),
    ("windows-1251", "Cyrillic (Windows 1251)"),
    ("shift_jis", "Japanese (Shift JIS)"),
    ("gbk", "Chinese Simplified (GBK)"),
    ("euc-kr", "Korean (EUC-KR)"),
];

pub fn known(label: &str) -> Option<&'static str> {
    ENCODINGS.iter().map(|(l, _)| *l).find(|l| *l == label)
}

/// Encoding dari BOM dan panjang BOM-nya.
pub fn sniff_bom(bytes: &[u8]) -> Option<(&'static str, usize)> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        Some(("utf-8", 3))
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        Some(("utf-16le", 2))
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        Some(("utf-16be", 2))
    } else {
        None
    }
}

fn utf16(body: &[u8], le: bool) -> String {
    let units: Vec<u16> = body.chunks(2).map(|c| {
        let (a, b) = (c[0], *c.get(1).unwrap_or(&0));
        if le { u16::from_le_bytes([a, b]) } else { u16::from_be_bytes([a, b]) }
    }).collect();
    String::from_utf16_lossy(&units)
}

/// Teks dari byte (tanpa BOM) dengan encoding tertentu. Byte yang tidak
/// valid menjadi U+FFFD.
pub fn decode_with(label: &str, body: &[u8]) -> String {
    match label {
        "utf-8" => String::from_utf8_lossy(body).into_owned(),
        "utf-16le" => utf16(body, true),
        "utf-16be" => utf16(body, false),
        // encoding_rs memetakan label ini ke Windows-1252 (standar WHATWG);
        // Latin-1 asli: tiap byte satu code point.
        "iso-8859-1" => body.iter().map(|&b| b as char).collect(),
        other => match encoding_rs::Encoding::for_label(other.as_bytes()) {
            Some(enc) => enc.decode_without_bom_handling(body).0.into_owned(),
            None => String::from_utf8_lossy(body).into_owned(),
        },
    }
}

/// Hasil baca: teks, encoding, dan apakah ada BOM.
#[derive(Debug, PartialEq)]
pub struct Decoded {
    pub text: String,
    pub encoding: String,
    pub bom: bool,
}

/// Baca byte file. `forced` = encoding pilihan pengguna (Reopen with encoding).
pub fn decode(bytes: &[u8], forced: Option<&str>) -> Result<Decoded, String> {
    let bom = sniff_bom(bytes);
    if let Some(label) = forced {
        let label = known(label).ok_or_else(|| format!("encoding: {} is not supported", label))?;
        let body = match bom {
            Some((b, n)) if b == label => &bytes[n..],
            _ => bytes,
        };
        return Ok(Decoded { text: decode_with(label, body), encoding: label.to_string(), bom: bom.is_some_and(|(b, _)| b == label) });
    }
    if let Some((label, n)) = bom {
        return Ok(Decoded { text: decode_with(label, &bytes[n..]), encoding: label.to_string(), bom: true });
    }
    let head = &bytes[..bytes.len().min(8192)];
    if head.contains(&0) {
        return Err("binary: this file is not text".to_string());
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok(Decoded { text: s.to_string(), encoding: "utf-8".into(), bom: false }),
        Err(_) => Ok(Decoded { text: decode_with("windows-1252", bytes), encoding: "windows-1252".into(), bom: false }),
    }
}

/// Byte file dari teks. Karakter yang tidak ada di encoding itu ditolak
/// (bukan diganti diam-diam), supaya isi file tidak rusak.
pub fn encode(text: &str, label: &str, bom: bool) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() + 3);
    match label {
        "utf-8" => {
            if bom {
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            out.extend_from_slice(text.as_bytes());
        }
        "utf-16le" | "utf-16be" => {
            let le = label == "utf-16le";
            if bom {
                out.extend_from_slice(if le { &[0xFF, 0xFE] } else { &[0xFE, 0xFF] });
            }
            for u in text.encode_utf16() {
                out.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
            }
        }
        "iso-8859-1" => {
            for c in text.chars() {
                let n = c as u32;
                if n > 0xFF {
                    return Err(unmappable(c, label));
                }
                out.push(n as u8);
            }
        }
        other => {
            let enc = encoding_rs::Encoding::for_label(other.as_bytes()).ok_or_else(|| format!("encoding: {} is not supported", other))?;
            let mut encoder = enc.new_encoder();
            let mut buf = vec![0u8; encoder.max_buffer_length_from_utf8_without_replacement(text.len()).unwrap_or(text.len() * 4)];
            let (res, _read, written) = encoder.encode_from_utf8_without_replacement(text, &mut buf, true);
            match res {
                encoding_rs::EncoderResult::InputEmpty => out.extend_from_slice(&buf[..written]),
                encoding_rs::EncoderResult::Unmappable(c) => return Err(unmappable(c, label)),
                encoding_rs::EncoderResult::OutputFull => return Err("encoding: output buffer too small".into()),
            }
        }
    }
    Ok(out)
}

fn unmappable(c: char, label: &str) -> String {
    let name = ENCODINGS.iter().find(|(l, _)| *l == label).map(|(_, n)| *n).unwrap_or(label);
    format!("encoding: {} can't be saved as {}. Save with encoding UTF-8 instead.", c.escape_unicode(), name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_with_bom_round_trips() {
        for (label, bom) in [("utf-16le", [0xFFu8, 0xFE]), ("utf-16be", [0xFE, 0xFF])] {
            let bytes = encode("héllo\n", label, true).unwrap();
            assert_eq!(&bytes[..2], &bom);
            let d = decode(&bytes, None).unwrap();
            assert_eq!(d, Decoded { text: "héllo\n".into(), encoding: label.into(), bom: true });
        }
    }

    #[test]
    fn non_utf8_falls_back_to_windows_1252() {
        let d = decode(b"caf\xe9 \x80", None).unwrap();
        assert_eq!(d.text, "café €");
        assert_eq!(d.encoding, "windows-1252");
        assert_eq!(encode(&d.text, "windows-1252", false).unwrap(), b"caf\xe9 \x80");
    }

    #[test]
    fn latin1_is_byte_per_char() {
        let d = decode(b"\x80\xe9", Some("iso-8859-1")).unwrap();
        assert_eq!(d.text, "\u{80}é");
        assert_eq!(encode(&d.text, "iso-8859-1", false).unwrap(), b"\x80\xe9");
        assert!(encode("€", "iso-8859-1", false).unwrap_err().starts_with("encoding:"));
    }

    #[test]
    fn unmappable_is_rejected() {
        assert!(encode("日本", "windows-1252", false).unwrap_err().contains("UTF-8"));
        assert_eq!(encode("日本", "shift_jis", false).unwrap(), b"\x93\xfa\x96\x7b");
    }

    #[test]
    fn forced_encoding_and_binary() {
        assert_eq!(decode("é".as_bytes(), Some("windows-1252")).unwrap().text, "Ã©");
        assert!(decode(b"PK\x03\x04\0\0", None).unwrap_err().starts_with("binary:"));
        assert!(decode(b"x", Some("klingon")).is_err());
    }
}
