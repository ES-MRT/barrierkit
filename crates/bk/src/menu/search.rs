pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            '\u{300}'..='\u{36f}' => {}
            'ß' => folded.push_str("ss"),
            'æ' => folded.push_str("ae"),
            'œ' => folded.push_str("oe"),
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'ą' | 'ă' | 'ā' => folded.push('a'),
            'é' | 'è' | 'ë' | 'ê' | 'ě' | 'ę' | 'ē' | 'ė' => folded.push('e'),
            'í' | 'ì' | 'ï' | 'î' | 'ı' | 'ī' | 'į' => folded.push('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' | 'ő' | 'ō' => folded.push('o'),
            'ú' | 'ù' | 'ü' | 'û' | 'ů' | 'ű' | 'ū' | 'ų' => folded.push('u'),
            'ý' | 'ÿ' => folded.push('y'),
            'ñ' | 'ń' | 'ň' | 'ņ' => folded.push('n'),
            'ç' | 'č' | 'ć' => folded.push('c'),
            'š' | 'ś' | 'ş' | 'ș' => folded.push('s'),
            'ğ' | 'ģ' => folded.push('g'),
            'ķ' => folded.push('k'),
            'ž' | 'ź' | 'ż' => folded.push('z'),
            'ř' | 'ŕ' => folded.push('r'),
            'ł' | 'ľ' | 'ĺ' | 'ļ' => folded.push('l'),
            'ď' | 'đ' => folded.push('d'),
            'ť' | 'ț' | 'ţ' => folded.push('t'),
            other => folded.push(other),
        }
    }
    folded
}

pub fn word_start(name: &str, query: &str) -> bool {
    name.char_indices().any(|(index, _)| {
        if index == 0 {
            return false;
        }
        let before = name[..index].chars().next_back();
        let boundary = before.is_none_or(|ch| !ch.is_alphanumeric());
        boundary && name[index..].starts_with(query)
    })
}

#[cfg(test)]
mod tests {
    use super::fold;

    #[test]
    fn a_name_is_found_without_its_accents() {
        let names = [
            ("Ağ Bağlantısı", "ag baglantisi"),
            ("Rögzítő", "rogzito"),
            ("Șterge", "sterge"),
            ("Œuvre", "oeuvre"),
            ("İzmir", "izmir"),
        ];
        for (name, plain) in names {
            assert_eq!(fold(name), plain);
        }
    }
}
