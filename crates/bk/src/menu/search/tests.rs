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
