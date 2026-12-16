//! Typed numbers and dates in Spain's and Ukraine's formats reach the engine as en-US input.

use gridcraft_core::parse::{delocalize_input, localize_number, parse_input};
use gridcraft_core::{DateSystem, Region, Value};

/// What `typed` becomes in `region`: the value and the automatic format.
fn read(typed: &str, region: &'static Region) -> (Value, Option<&'static str>) {
    let en = delocalize_input(typed, region);
    let p = parse_input(en.as_deref().unwrap_or(typed), DateSystem::D1900);
    (p.value, p.format)
}

fn number(typed: &str, region: &'static Region) -> Option<f64> {
    match read(typed, region).0 {
        Value::Number(n) => Some(n),
        _ => None,
    }
}

#[test]
fn spanish_numbers_use_a_decimal_comma_and_dot_groups() {
    let es = gridcraft_core::region::lookup("es-ES");
    assert_eq!(number("1,5", es), Some(1.5));
    assert_eq!(number("-0,25", es), Some(-0.25));
    assert_eq!(read("1.234,50", es), (Value::Number(1234.5), Some("#,##0.00")));
    assert_eq!(read("1.234.567", es), (Value::Number(1234567.0), Some("#,##0")));
    assert_eq!(read("12,5%", es), (Value::Number(0.125), Some("0.00%")));
    assert_eq!(read("12,50 €", es), (Value::Number(12.5), Some("#,##0.00 \"€\"")));
    assert_eq!(read("1.250 €", es), (Value::Number(1250.0), Some("#,##0 \"€\"")));
    assert_eq!(read("-3,75€", es), (Value::Number(-3.75), Some("#,##0.00 \"€\"")));
    assert_eq!(number("1,5E+3", es), Some(1500.0));
    assert_eq!(read("verdadero", es).0, Value::Bool(true));
    // Not numbers in Spain: bad groups, two decimal commas, words.
    for text in ["1.23,5", "1,2,3", "12,5 kg", "abc 1,5"] {
        assert!(matches!(read(text, es).0, Value::Text(_)), "{text}");
    }
    // Plain integers, ISO dates and times need no rewriting.
    for text in ["42", "2026-11-05", "10:30", "=SUMA(1;2)", "'1,5"] {
        assert_eq!(delocalize_input(text, es), None, "{text}");
    }
}

#[test]
fn ukrainian_numbers_group_with_spaces_and_take_the_hryvnia() {
    let uk = gridcraft_core::region::lookup("uk-UA");
    assert_eq!(read("1 234,50", uk), (Value::Number(1234.5), Some("#,##0.00")));
    assert_eq!(read("1\u{a0}234\u{a0}567", uk), (Value::Number(1234567.0), Some("#,##0")));
    assert_eq!(read("99,90 ₴", uk), (Value::Number(99.9), Some("#,##0.00 \"₴\"")));
    assert_eq!(read("1 500 грн", uk), (Value::Number(1500.0), Some("#,##0 \"грн\"")));
    assert_eq!(number("0,5", uk), Some(0.5));
    // A dot decimal after grouped digits mixes two conventions: text, not 1234.5.
    for text in ["1 234.5", "1\u{a0}234.50", "-1 234.5 ₴"] {
        assert!(matches!(read(text, uk).0, Value::Text(_)), "{text}");
    }
}

#[test]
fn dates_are_day_first_outside_the_united_states() {
    let serial = |y, m, d| gridcraft_core::date::serial_from_ymd(DateSystem::D1900, y, m, d);
    let es = gridcraft_core::region::lookup("es-ES");
    let uk = gridcraft_core::region::lookup("uk-UA");
    assert_eq!(read("5/11/2026", es), (Value::Number(serial(2026, 11, 5).unwrap()), Some("m/d/yyyy")));
    assert_eq!(number("31/12/2026", es), serial(2026, 12, 31));
    assert_eq!(number("05.11.2026", uk), serial(2026, 11, 5));
    assert_eq!(number("5-11-26", es), serial(2026, 11, 5));
    // With a time.
    let with_time = number("05.11.2026 10:30", uk).unwrap();
    assert!((with_time - serial(2026, 11, 5).unwrap() - 10.5 / 24.0).abs() < 1e-9);
    // en-US keeps month first.
    assert_eq!(number("5/11/2026", gridcraft_core::region::lookup("en-US")), serial(2026, 5, 11));
    // No 31st month.
    assert_eq!(read("12/31/2026", es).0, Value::text("12/31/2026"));
    assert_eq!(read("31/02/2026", uk).0, Value::text("31/02/2026"));
    // `1.5` is not 1 May.
    assert_eq!(delocalize_input("1.5", uk), None);
}

#[test]
fn constants_are_edited_with_the_regions_decimal_separator() {
    assert_eq!(localize_number("1234.5", gridcraft_core::region::lookup("es-ES")), "1234,5");
    assert_eq!(localize_number("-0.25", gridcraft_core::region::lookup("uk-UA")), "-0,25");
    assert_eq!(localize_number("1.5E+20", gridcraft_core::region::lookup("es-ES")), "1,5E+20");
    assert_eq!(localize_number("1234.5", gridcraft_core::region::lookup("en-US")), "1234.5");
    assert_eq!(localize_number("Total 1.5", gridcraft_core::region::lookup("es-ES")), "Total 1.5");
    assert_eq!(localize_number("42", gridcraft_core::region::lookup("es-ES")), "42");
    // What is shown for editing reads back as the same number.
    for raw in ["1234.5", "-0.001", "3.14159", "1E-7"] {
        let shown = localize_number(raw, gridcraft_core::region::lookup("es-ES"));
        assert_eq!(number(&shown, gridcraft_core::region::lookup("es-ES")), raw.parse().ok(), "{raw}");
    }
}

#[test]
fn hostile_input_never_panics() {
    let long = "1.".repeat(10_000);
    for text in ["", " ", ",", ".", "€", "₴", "-", "1,", ",5", "1 ", "\u{a0}", "//", "1/2/3/4", "31/02/2026", "ñ1,5", long.as_str()] {
        for &region in gridcraft_core::region::all() {
            let _ = read(text, region);
            let _ = localize_number(text, region);
        }
    }
}

#[test]
fn arithmetic_reads_only_the_en_us_currency() {
    use gridcraft_core::parse::{number_stored_as_text, parse_number_text};
    // Excel en-US coerces "$3" in a formula but not "250 грн" ("250 грн"+1 is #VALUE!).
    assert_eq!(parse_number_text("$3"), Some(3.0));
    for text in ["250 грн", "12.50 €", "€5", "100 ₴", "7 грн."] {
        assert_eq!(parse_number_text(text), None, "{text}");
    }
    // Typed entry and the stored-as-text check still read them.
    assert_eq!(number_stored_as_text("12.50 €"), Some(12.5));
}

#[test]
fn ukrainian_booleans_read_in_any_case() {
    let uk = gridcraft_core::region::lookup("uk-UA");
    for (typed, value) in [("ІСТИНА", true), ("істина", true), ("Хибність", false), ("хибність", false)] {
        assert_eq!(read(typed, uk).0, Value::Bool(value), "{typed}");
    }
    // Each region reads its own words only.
    assert!(matches!(read("істина", gridcraft_core::region::lookup("es-ES")).0, Value::Text(_)));
    assert!(matches!(read("verdadero", uk).0, Value::Text(_)));
}

#[test]
fn a_sign_after_the_euro_inside_parentheses_is_not_a_number() {
    use gridcraft_core::parse::number_stored_as_text;
    // Excel reads no sign inside accounting parentheses, after a currency symbol either.
    for text in ["(€-5)", "(€ -5)", "(€+5)", "($-5)"] {
        assert_eq!(parse_input(text, DateSystem::D1900).value, Value::text(text), "{text}");
        assert_eq!(number_stored_as_text(text), None, "{text}");
    }
    assert_eq!(parse_input("(€5)", DateSystem::D1900).value, Value::Number(-5.0));
    assert_eq!(number_stored_as_text("(€5)"), Some(-5.0));
}

#[test]
fn czech_romanian_and_lithuanian_numbers_and_dates() {
    let serial = |y, m, d| gridcraft_core::date::serial_from_ymd(DateSystem::D1900, y, m, d);
    let (cs, ro, lt) = (gridcraft_core::region::lookup("cs-CZ"), gridcraft_core::region::lookup("ro-RO"), gridcraft_core::region::lookup("lt-LT"));
    assert_eq!(Some(gridcraft_core::region::lookup("cs-CZ")), Some(cs));
    assert_eq!(Some(gridcraft_core::region::lookup("ro_RO.UTF-8")), Some(ro));
    assert_eq!(Some(gridcraft_core::region::lookup("lt")), Some(lt));
    // Czech and Lithuanian group with spaces, Romanian with dots; all three use a decimal comma.
    assert_eq!(read("1 234,50", cs), (Value::Number(1234.5), Some("#,##0.00")));
    assert_eq!(read("1\u{a0}234,50", lt), (Value::Number(1234.5), Some("#,##0.00")));
    assert_eq!(read("1.234,50", ro), (Value::Number(1234.5), Some("#,##0.00")));
    assert_eq!(read("99,90 Kč", cs), (Value::Number(99.9), Some("#,##0.00 \"Kč\"")));
    assert_eq!(read("1.500 lei", ro), (Value::Number(1500.0), Some("#,##0 \"lei\"")));
    assert_eq!(read("12,50 €", lt), (Value::Number(12.5), Some("#,##0.00 \"€\"")));
    assert!(matches!(read("1 234.5", cs).0, Value::Text(_)));
    // Day first in Czechia and Romania; Lithuania's year-first dates need no rewriting.
    assert_eq!(number("5.11.2026", cs), serial(2026, 11, 5));
    assert_eq!(number("05.11.2026", ro), serial(2026, 11, 5));
    assert_eq!(delocalize_input("2026-11-05", lt), None);
    assert_eq!(number("2026-11-05", lt), serial(2026, 11, 5));
    // Czech writes the booleans PRAVDA and NEPRAVDA, as its formulas do; Romanian and
    // Lithuanian keep the English names.
    assert_eq!(read("TRUE", cs).0, Value::Bool(true));
    assert_eq!(read("pravda", cs).0, Value::Bool(true));
    assert_eq!(read("NEPRAVDA", cs).0, Value::Bool(false));
    assert_eq!(delocalize_input("adevărat", ro), None);
    assert_eq!(read("TRUE", lt).0, Value::Bool(true));
}

#[test]
fn german_numbers_dates_and_booleans() {
    let serial = |y, m, d| gridcraft_core::date::serial_from_ymd(DateSystem::D1900, y, m, d);
    let de = gridcraft_core::region::lookup("de-DE");
    assert_eq!(Some(gridcraft_core::region::lookup("de-DE")), Some(de));
    assert_eq!(Some(gridcraft_core::region::lookup("de_AT")), Some(de));
    assert_eq!(read("1.234,50", de), (Value::Number(1234.5), Some("#,##0.00")));
    assert_eq!(read("12,50 €", de), (Value::Number(12.5), Some("#,##0.00 \"€\"")));
    assert_eq!(number("5.11.2026", de), serial(2026, 11, 5));
    assert_eq!(read("wahr", de).0, Value::Bool(true));
    assert_eq!(read("FALSCH", de).0, Value::Bool(false));
}

#[test]
fn french_numbers_dates_and_booleans() {
    let serial = |y, m, d| gridcraft_core::date::serial_from_ymd(DateSystem::D1900, y, m, d);
    let r = gridcraft_core::region::lookup("fr-FR");
    assert_eq!(Some(gridcraft_core::region::lookup("fr-FR")), Some(r));
    assert_eq!(r.tag, "fr-FR");
    assert_eq!(read("1 234,5", r).0, Value::Number(1234.5));
    assert_eq!(read("12,50 €", r), (Value::Number(12.5), Some("#,##0.00 \"€\"")));
    assert_eq!(number("5/11/2026", r), serial(2026, 11, 5));
    assert_eq!(read("faux", r).0, Value::Bool(false));
}

#[test]
fn italian_numbers_dates_and_booleans() {
    let serial = |y, m, d| gridcraft_core::date::serial_from_ymd(DateSystem::D1900, y, m, d);
    let r = gridcraft_core::region::lookup("it-IT");
    assert_eq!(Some(gridcraft_core::region::lookup("it-IT")), Some(r));
    assert_eq!(r.tag, "it-IT");
    assert_eq!(read("1.234,5", r).0, Value::Number(1234.5));
    assert_eq!(read("12,50 €", r), (Value::Number(12.5), Some("#,##0.00 \"€\"")));
    assert_eq!(number("5/11/2026", r), serial(2026, 11, 5));
    assert_eq!(read("falso", r).0, Value::Bool(false));
}

#[test]
fn polish_numbers_dates_and_booleans() {
    let serial = |y, m, d| gridcraft_core::date::serial_from_ymd(DateSystem::D1900, y, m, d);
    let r = gridcraft_core::region::lookup("pl-PL");
    assert_eq!(Some(gridcraft_core::region::lookup("pl-PL")), Some(r));
    assert_eq!(r.tag, "pl-PL");
    assert_eq!(read("1 234,5", r).0, Value::Number(1234.5));
    assert_eq!(read("12,50 zł", r), (Value::Number(12.5), Some("#,##0.00 \"zł\"")));
    assert_eq!(number("5.11.2026", r), serial(2026, 11, 5));
    assert_eq!(read("fałsz", r).0, Value::Bool(false));
}

#[test]
fn portuguese_regions_read_a_decimal_comma_and_write_their_own_money() {
    let serial = |y, m, d| gridcraft_core::date::serial_from_ymd(DateSystem::D1900, y, m, d);
    let (br, pt) = (gridcraft_core::region::lookup("pt-BR"), gridcraft_core::region::lookup("pt-PT"));
    assert_eq!((br.tag, pt.tag), ("pt-BR", "pt-PT"));
    for r in [br, pt] {
        assert_eq!(number("1,5", r), Some(1.5), "{}", r.tag);
        assert_eq!(number("5/11/2026", r), serial(2026, 11, 5), "{}", r.tag);
        assert_eq!(read("verdadeiro", r).0, Value::Bool(true), "{}", r.tag);
        assert_eq!(r.decimal, ',');
    }
    assert_eq!(read("1.234,50", br), (Value::Number(1234.5), Some("#,##0.00")));
    assert_eq!(read("1\u{a0}234,50", pt), (Value::Number(1234.5), Some("#,##0.00")));
    assert_eq!(read("12,50 €", pt), (Value::Number(12.5), Some("#,##0.00 \"€\"")));
    // Brazil writes the symbol first and Portugal after the amount.
    assert!(br.currency_format.contains("R$") && br.currency_first());
    assert!(pt.currency_format.contains('€') && !pt.currency_first());
    // A dot-grouped number is Brazilian; in Portugal a dot is not a group.
    assert!(matches!(read("1.234,50", pt).0, Value::Text(_)));
}
