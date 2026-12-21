use gridcraft_calc::is_known_function;
use gridcraft_formula::FormulaLocale;
use std::collections::HashSet;

#[test]
fn every_turkish_name_belongs_to_a_known_function() {
    let names = FormulaLocale::Tr.aliases();
    assert!(names.len() > 400, "{}", names.len());
    let mut seen = HashSet::new();
    for (en, tr) in names {
        assert!(is_known_function(en), "{en} is not a GridCraft function");
        assert_ne!(en, tr, "{en} needs no alias");
        // A Turkish name that is another function's English name would call the wrong function.
        assert!(!is_known_function(tr), "{tr} ({en}) shadows an English function");
        assert!(seen.insert(FormulaLocale::Tr.fold(tr)), "{tr} is listed twice");
    }
}
