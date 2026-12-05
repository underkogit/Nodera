const CP1251: [char; 128] = [
    'Ђ', 'Ѓ', '‚', 'ѓ', '„', '…', '†', '‡', '€', '‰', 'Љ', '‹', 'Њ', 'Ќ', 'Ћ', 'Џ', 'ђ', '‘', '’',
    '“', '”', '•', '–', '—', '\u{98}', '™', 'љ', '›', 'њ', 'ќ', 'ћ', 'џ', '\u{a0}', 'Ў', 'ў', 'Ј',
    '¤', 'Ґ', '¦', '§', 'Ё', '©', 'Є', '«', '¬', '\u{ad}', '®', 'Ї', '°', '±', 'І', 'і', 'ґ', 'µ',
    '¶', '·', 'ё', '№', 'є', '»', 'ј', 'Ѕ', 'ѕ', 'ї', 'А', 'Б', 'В', 'Г', 'Д', 'Е', 'Ж', 'З', 'И',
    'Й', 'К', 'Л', 'М', 'Н', 'О', 'П', 'Р', 'С', 'Т', 'У', 'Ф', 'Х', 'Ц', 'Ч', 'Ш', 'Щ', 'Ъ', 'Ы',
    'Ь', 'Э', 'Ю', 'Я', 'а', 'б', 'в', 'г', 'д', 'е', 'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о',
    'п', 'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я',
];

const CP866: [char; 128] = [
    'А', 'Б', 'В', 'Г', 'Д', 'Е', 'Ж', 'З', 'И', 'Й', 'К', 'Л', 'М', 'Н', 'О', 'П', 'Р', 'С', 'Т',
    'У', 'Ф', 'Х', 'Ц', 'Ч', 'Ш', 'Щ', 'Ъ', 'Ы', 'Ь', 'Э', 'Ю', 'Я', 'а', 'б', 'в', 'г', 'д', 'е',
    'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о', 'п', '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕',
    '╣', '║', '╗', '╝', '╜', '╛', '┐', '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦',
    '╠', '═', '╬', '╧', '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐',
    '▀', 'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я', 'Ё', 'ё',
    'Є', 'є', 'Ї', 'ї', 'Ў', 'ў', '°', '∙', '·', '√', '№', '¤', '■', '\u{a0}',
];

pub fn decode(bytes: &[u8], format: &str) -> Result<String, String> {
    let format = format.trim().to_lowercase();

    match format.as_str() {
        "" | "auto" | "auto (bom)" => Ok(automatic(bytes)),
        "utf-8" | "utf8" => Ok(String::from_utf8_lossy(bytes).into_owned()),
        "utf-16 le" | "utf-16le" | "utf16le" | "unicode" => Ok(utf16(bytes, true)),
        "utf-16 be" | "utf-16be" | "utf16be" => Ok(utf16(bytes, false)),
        "windows-1251" | "cp1251" | "win1251" | "1251" => Ok(codepage(bytes, &CP1251)),
        "cp866" | "ibm866" | "dos" | "866" => Ok(codepage(bytes, &CP866)),
        "latin-1" | "latin1" | "iso-8859-1" | "1252" => Ok(latin1(bytes)),
        "ascii" => Ok(ascii(bytes)),
        other => Err(format!("unknown encoding: {other}")),
    }
}

fn automatic(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(b"\xef\xbb\xbf") {
        return String::from_utf8_lossy(rest).into_owned();
    }

    if let Some(rest) = bytes.strip_prefix(b"\xff\xfe") {
        return utf16(rest, true);
    }

    if let Some(rest) = bytes.strip_prefix(b"\xfe\xff") {
        return utf16(rest, false);
    }

    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => codepage(bytes, &CP1251),
    }
}

fn utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();

    char::decode_utf16(units)
        .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn codepage(bytes: &[u8], table: &[char; 128]) -> String {
    bytes
        .iter()
        .map(|byte| match byte {
            0x00..=0x7f => char::from(*byte),
            _ => table[usize::from(byte - 0x80)],
        })
        .collect()
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| char::from(*byte)).collect()
}

fn ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| if byte.is_ascii() { char::from(*byte) } else { '?' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_keeps_the_text() {
        assert_eq!(decode("привет".as_bytes(), "UTF-8").unwrap(), "привет");
    }

    #[test]
    fn utf8_replaces_broken_bytes() {
        assert_eq!(decode(&[0x41, 0xff, 0x42], "utf-8").unwrap(), "A\u{fffd}B");
    }

    #[test]
    fn windows_1251_decodes_cyrillic() {
        let bytes = [0xcf, 0xf0, 0xe8, 0xe2, 0xe5, 0xf2];

        assert_eq!(decode(&bytes, "Windows-1251").unwrap(), "Привет");
    }

    #[test]
    fn cp866_decodes_cyrillic() {
        let bytes = [0x8f, 0xe0, 0xa8, 0xa2, 0xa5, 0xe2];

        assert_eq!(decode(&bytes, "CP866").unwrap(), "Привет");
    }

    #[test]
    fn utf16_decodes_both_orders() {
        let text = "ok!";
        let mut le = Vec::new();
        let mut be = Vec::new();

        for unit in text.encode_utf16() {
            le.extend_from_slice(&unit.to_le_bytes());
            be.extend_from_slice(&unit.to_be_bytes());
        }

        assert_eq!(decode(&le, "UTF-16 LE").unwrap(), text);
        assert_eq!(decode(&be, "UTF-16 BE").unwrap(), text);
    }

    #[test]
    fn auto_uses_the_byte_order_mark() {
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend("hi".encode_utf16().flat_map(u16::to_le_bytes));

        assert_eq!(decode(&bytes, "auto").unwrap(), "hi");
        assert_eq!(decode(b"\xef\xbb\xbfhello", "Auto (BOM)").unwrap(), "hello");
    }

    #[test]
    fn auto_falls_back_to_windows_1251() {
        assert_eq!(decode(&[0xcf, 0xf0, 0xe8], "auto").unwrap(), "При");
    }

    #[test]
    fn latin1_and_ascii_keep_one_byte_per_run() {
        assert_eq!(decode(&[0x41, 0xe9], "Latin-1").unwrap(), "Aé");
        assert_eq!(decode(&[0x41, 0xe9], "ASCII").unwrap(), "A?");
    }

    #[test]
    fn an_unknown_format_is_an_error() {
        assert_eq!(decode(b"a", "koi8-r").unwrap_err(), "unknown encoding: koi8-r");
    }
}
