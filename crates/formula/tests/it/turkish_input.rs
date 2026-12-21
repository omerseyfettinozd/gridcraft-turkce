use gridcraft_formula::{FormulaLocale, parse, parse_input, print, print_input};

fn input(src: &str) -> String {
    print(&parse_input(src, FormulaLocale::Tr, |_| false).unwrap())
}

#[test]
fn turkish_names_separators_and_decimal_comma() {
    for (src, expected) in [
        ("=TOPLA(A1:A10)", "SUM(A1:A10)"),
        ("EĞER(A1>0;\"Evet\";\"Hayır\")", "IF(A1>0,\"Evet\",\"Hayır\")"),
        ("DÜŞEYARA(A1;B1:C9;2;YANLIŞ)", "VLOOKUP(A1,B1:C9,2,FALSE)"),
        ("ÇAPRAZARA(A1;B:B;C:C)", "XLOOKUP(A1,B:B,C:C)"),
        ("YUVARLA(1,25;1)", "ROUND(1.25,1)"),
        // Functions Turkish Excel keeps in English.
        ("BYROW(A1:B2;LAMBDA(r;TOPLA(r)))", "BYROW(A1:B2,LAMBDA(r,SUM(r)))"),
    ] {
        assert_eq!(input(src), expected, "{src}");
    }
}

#[test]
fn turkish_dotted_and_dotless_i_match_either_way() {
    // A keyboard without Turkish letters types `I` for `İ`; a Turkish one types `i` for `İ` in
    // lower case and `ı` for `I`.
    for src in ["TARİH(2024;1;2)", "tarih(2024;1;2)", "TARIH(2024;1;2)"] {
        assert_eq!(input(src), "DATE(2024,1,2)", "{src}");
    }
    assert_eq!(input("yanlış"), "FALSE");
    assert_eq!(input("doğru"), "TRUE");
}

#[test]
fn turkish_round_trips_and_errors() {
    let expr = parse("IFERROR(VLOOKUP(A1,B:C,2,FALSE),#N/A)+1.5").unwrap();
    let shown = print_input(&expr, FormulaLocale::Tr, |_| false).unwrap();
    assert_eq!(shown, "EĞERHATA(DÜŞEYARA(A1;B:C;2;YANLIŞ);#YOK)+1,5");
    assert_eq!(input(&shown), print(&expr));
    assert_eq!(input("EĞERHATA(#SAYI/0!;0)"), "IFERROR(#DIV/0!,0)");
}

#[test]
fn turkish_table_specifiers_and_spill_error() {
    assert_eq!(input("TOPLA(Tablo1[[#Üstbilgiler];[Tutar]];Tablo1[#veriler])"), "SUM(Tablo1[[#Headers],[Tutar]],Tablo1[#Data])");
    let expr = parse("SUM(Tablo1[#All],Tablo1[[#Totals],[Tutar]])").unwrap();
    assert_eq!(print_input(&expr, FormulaLocale::Tr, |_| false).unwrap(), "TOPLA(Tablo1[#Tümü];Tablo1[[#Toplamlar];[Tutar]])");
    assert_eq!(input("EĞERHATA(#TAŞMA!;0)"), "IFERROR(#SPILL!,0)");
}
