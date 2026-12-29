//! Language selection must affect UI entry, never the canonical engine/file boundary.
use gridcraft_engine::{
    Session,
    core::{CellError, CellRef, Value},
};
use gridcraft_ui_egui::{SheetApp, UiState, i18n::Language};
use serde_json::json;

fn app() -> SheetApp {
    let mut session = Session::new();
    session.new_workbook();
    let mut app = crate::common::app(session);
    app.ui.language = Language::En;
    app
}
fn formula(app: &SheetApp) -> String {
    app.session.active().unwrap().wb.active().unwrap().cell(CellRef::new(0, 0)).unwrap().formula.as_ref().unwrap().text.to_string()
}
fn enter(app: &mut SheetApp, text: &str) -> bool {
    app.begin_edit(Some(text.into()), false);
    app.commit_edit(0, 0, false, false)
}

#[test]
fn language_controls_entry_display_persistence_and_xlsx_roundtrip() {
    let mut app = app();
    assert!(!enter(&mut app, "=SUM(1;2)"));
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    assert!(enter(&mut app, "=SI(VERDADERO;SUMA(1,5;2,25);0)"));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    let saved = app.run("file.save", json!({"format":"xlsx"})).unwrap();
    app.run("file.open", json!({"name":"locale.xlsx", "base64":saved["base64"]})).unwrap();
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SI(VERDADERO;SUMA(1,5;2,25);0)");
    assert!(app.commit_edit(0, 0, false, false));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    let state: UiState = serde_json::from_str(&serde_json::to_string(&app.ui).unwrap()).unwrap();
    assert_eq!(state.language, Language::Es);
    app.run("app.language.set", json!({"language":"en"})).unwrap();
    app.begin_edit(None, false);
    assert_eq!(app.editor.as_ref().unwrap().text, "=IF(TRUE,SUM(1.5,2.25),0)");
}

#[test]
fn language_does_not_change_api_syntax_or_an_edit_already_in_progress() {
    let mut app = app();
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    assert!(app.run("cell.set", json!({"cell":"A1","input":"=SUM(1,2)"})).is_ok());
    assert!(app.run("cell.set", json!({"cell":"A2","input":"=SUMA(1;2)"})).is_err());
    app.begin_edit(Some("=SUMA(1,5;2)".into()), false);
    app.run("app.language.set", json!({"language":"en"})).unwrap();
    assert!(app.commit_edit(0, 0, false, false));
    assert_eq!(formula(&app), "SUM(1.5,2)");
}

#[test]
fn defined_and_local_names_survive_localized_editing() {
    let mut app = app();
    app.run("formulas.defineName", json!({"name":"FALSO", "refersTo":"=7"})).unwrap();
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    assert!(enter(&mut app, "=LET(SUMA;LAMBDA(x;x+1);SUMA(2))+FALSO"));
    let original = formula(&app);
    app.begin_edit(None, false);
    assert_eq!(app.editor.as_ref().unwrap().text, "=LET(SUMA;LAMBDA(x;x+1);SUMA(2))+FALSO");
    assert!(app.commit_edit(0, 0, false, false));
    assert_eq!(formula(&app), original);
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(10.0));
}

#[test]
fn localized_argument_hints_ignore_decimal_commas_arrays_and_nested_calls() {
    let mut app = app();
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    for (text, expected) in [("=SI(1,5;SUMA(2;3);", 2), ("=SUMA({1,5\\2;3\\4};", 1), ("=SUMA(Table1[[a],[b]];", 1)] {
        app.begin_edit(Some(text.into()), false);
        assert_eq!(app.editor.as_ref().unwrap().current_function().unwrap().1, expected);
    }
}

#[test]
/// Spanish autocomplete offers `SUMA` instead of `SUM`; accepting it inserts `=SUMA(`, and English switches back.
fn localized_autocomplete_is_rendered_and_inserts_the_selected_name() {
    let mut app = app();
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h.state_mut().begin_edit(Some("=SU".into()), true);
    h.run_steps(4);
    h.input_mut().events.push(egui::Event::Text("M".into()));
    h.run_steps(4);
    assert!(h.state().editor.as_ref().unwrap().autocomplete.iter().any(|n| n == "SUMA"));
    assert!(!h.state().editor.as_ref().unwrap().autocomplete.iter().any(|n| n == "SUM"));
    if let Ok(path) = std::env::var("GRIDCRAFT_LOCALE_SCREENSHOT") {
        h.render().unwrap().save(path).unwrap();
    }
    let ed = h.state_mut().editor.as_mut().unwrap();
    ed.ac_index = ed.autocomplete.iter().position(|n| n == "SUMA").unwrap();
    assert!(ed.accept_autocomplete());
    assert_eq!(ed.text, "=SUMA(");
    h.run_steps(4);
    h.input_mut().events.push(egui::Event::Text("1,5;".into()));
    h.run_steps(4);
    assert_eq!(h.state().editor.as_ref().unwrap().current_function(), Some(("SUMA".into(), 1)));
    if let Ok(path) = std::env::var("GRIDCRAFT_LOCALE_SCREENSHOT") {
        h.render().unwrap().save(std::path::Path::new(&path).with_file_name("spanish-hints.png")).unwrap();
        h.state_mut().cancel_edit();
        h.state_mut().ui.ribbon_tab = "View".into();
        h.run_steps(4);
        h.render().unwrap().save(std::path::Path::new(&path).with_file_name("spanish-setting.png")).unwrap();
    }
    h.state_mut().cancel_edit();
    h.state_mut().run("app.language.set", json!({"language":"en"})).unwrap();
    h.state_mut().begin_edit(Some("=SU".into()), true);
    h.run_steps(4);
    h.input_mut().events.push(egui::Event::Text("M".into()));
    h.run_steps(4);
    assert!(h.state().editor.as_ref().unwrap().autocomplete.iter().any(|n| n == "SUM"));
    assert!(!h.state().editor.as_ref().unwrap().autocomplete.iter().any(|n| n == "SUMA"));
}

#[test]
fn locale_preserves_text_cells_and_existing_entry_conveniences() {
    let mut app = app();
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    assert!(enter(&mut app, "=SUMA(1,5;2"));
    assert_eq!(formula(&app), "SUM(1.5,2)");
    assert!(enter(&mut app, "-1,5"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(-1.5));
    app.run("home.numberFormat", json!({"format":"@"})).unwrap();
    assert!(enter(&mut app, "=SUM(1,2)"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::text("=SUM(1,2)"));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SUM(1,2)");
}

#[test]
fn empty_cell_autosum_places_caret_inside_parentheses() {
    let mut app = app();
    app.run("formulas.autoSum", json!({"enter": false})).unwrap();
    let ed = app.editor.as_ref().unwrap();
    assert_eq!(ed.text, "=SUM()");
    assert_eq!(ed.caret, ed.text.chars().count() - 1);
}

#[test]
/// Insert Function and AutoSum use `=SUMA(`, while user-supplied formula text is not translated twice.
fn canonical_engine_templates_enter_the_selected_formula_language() {
    let mut app = app();
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    app.run("formulas.insertFunction", json!({"name":"SUM"})).unwrap();
    assert_eq!(app.editor.as_ref().unwrap().text, "=SUMA(");
    app.cancel_edit();
    app.run("cell.set", json!({"cell":"A1","input":"2"})).unwrap();
    app.run("selection.set", json!({"range":"A2"})).unwrap();
    app.run("formulas.autoSum", json!({"enter":false})).unwrap();
    assert!(app.editor.as_ref().unwrap().text.starts_with("=SUMA("));
    app.cancel_edit();
    // Text supplied by the user is already in the selected UI syntax; do not translate it twice.
    app.begin_edit(Some("=SUMA(1,5;2)".into()), false);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SUMA(1,5;2)");
    assert!(app.commit_edit(0, 0, false, false));
    if let Ok(path) = std::env::var("GRIDCRAFT_LOCALE_SCREENSHOT") {
        app.ui.ribbon_tab = "Formulas".into();
        app.run("formulas.insertFunction", json!({"name":"SUM"})).unwrap();
        let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SheetApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(5);
        h.render().unwrap().save(std::path::Path::new(&path).with_file_name("spanish-ribbon-template.png")).unwrap();
    }
}

/// Portuguese entry: pt-BR and pt-PT share most names (`SOMA`, `SE`, `PROCV`, `MÉDIA`) and differ in
/// others (`SEERRO`/`SE.ERRO`, `CONT.SE`/`CONTAR.SE`); both take `;`, the decimal comma and
/// `VERDADEIRO`/`FALSO`, and store English.
#[test]
fn portuguese_entry_uses_each_variants_names_and_stores_english() {
    use gridcraft_engine::formula::FormulaLocale;
    assert_eq!(Language::PtBr.formula_locale(), FormulaLocale::PtBr);
    assert_eq!(Language::PtPt.formula_locale(), FormulaLocale::PtPt);
    for (code, language, text, shown) in [
        ("pt-BR", Language::PtBr, "=SEERRO(PROCV(VERDADEIRO;A2:B3;2;FALSO);SOMA(1,5;2,25))", "IFERROR(VLOOKUP(TRUE,A2:B3,2,FALSE),SUM(1.5,2.25))"),
        ("pt-PT", Language::PtPt, "=SE.ERRO(PROCV(VERDADEIRO;A2:B3;2;FALSO);SOMA(1,5;2,25))", "IFERROR(VLOOKUP(TRUE,A2:B3,2,FALSE),SUM(1.5,2.25))"),
    ] {
        let mut app = app();
        app.run("app.language.set", json!({"code": code})).unwrap();
        assert_eq!(app.ui.language, language);
        assert!(enter(&mut app, text), "{code}");
        assert_eq!(formula(&app), shown, "{code}");
        app.begin_edit(None, true);
        assert_eq!(app.editor.as_ref().unwrap().text, text, "{code}");
        assert!(app.commit_edit(0, 0, false, false));
        // English separators are not Portuguese ones.
        assert!(!enter(&mut app, "=SUM(1.5,2.25)"), "{code}");
        // Numbers and booleans are typed the region's way.
        assert!(enter(&mut app, "1,5"));
        assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(1.5));
        assert!(enter(&mut app, "falso"));
        assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Bool(false));
        let restored: UiState = serde_json::from_str(&serde_json::to_string(&app.ui).unwrap()).unwrap();
        assert_eq!(restored.language, language);
    }
}

/// "Use English function names" keeps the Portuguese separators for both variants.
#[test]
fn portuguese_english_function_names_option_keeps_the_separators() {
    use gridcraft_engine::formula::FormulaLocale;
    for (code, language) in [("pt-BR", Language::PtBr), ("pt-PT", Language::PtPt)] {
        let mut app = app();
        app.run("app.language.set", json!({"code": code})).unwrap();
        assert_eq!(app.run("options.englishFunctionNames", json!({"on": true})).unwrap(), json!({"on": true}));
        assert_eq!(app.ui.formula_locale(), FormulaLocale::Semicolon, "{code}");
        assert_eq!(language.formula_locale_with(true), FormulaLocale::Semicolon);
        assert!(enter(&mut app, "=IF(TRUE;SUM(1,5;2);0)"), "{code}");
        assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2),0)", "{code}");
        assert!(
            !enter(&mut app, "=SOMA(1;2)") || app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)) != Value::Number(3.0),
            "{code}"
        );
        app.run("options.englishFunctionNames", json!({"on": false})).unwrap();
        assert_eq!(app.ui.formula_locale(), language.formula_locale(), "{code}");
    }
}

#[test]
fn czech_interface_reads_english_names_with_czech_separators() {
    // Czech has its own formula names (`SUMA`); an English name typed with Czech separators is
    // still read, and shows in Czech afterwards. English separators are not Czech ones.
    let mut app = app();
    app.run("app.language.set", json!({"code":"cs-CZ"})).unwrap();
    assert_eq!(app.ui.language, Language::Cs);
    assert!(enter(&mut app, "=SUM(1,5;2,25)"));
    assert_eq!(formula(&app), "SUM(1.5,2.25)");
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SUMA(1,5;2,25)");
    assert!(!enter(&mut app, "=SUM(1.5,2.25)"));
    let restored: UiState = serde_json::from_str(&serde_json::to_string(&app.ui).unwrap()).unwrap();
    assert_eq!(restored.language, Language::Cs);
}

#[test]
fn user_defined_prefix_is_hidden_while_editing_and_kept_on_commit() {
    // Excel shows `_xludf.EOMONTH()` as `=EOMONTH()`; the cell still holds the user-defined call
    // (#726), and committing the edit unchanged must not turn it into the built-in.
    let mut app = app();
    app.run("cell.set", json!({"cell":"A1","input":"=_xludf.EOMONTH()&_xludf.CONCAT(\"_xludf.x\")"})).unwrap();
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=EOMONTH()&CONCAT(\"_xludf.x\")");
    assert!(app.commit_edit(0, 0, false, false));
    assert_eq!(formula(&app), "_xludf.EOMONTH()&_xludf.CONCAT(\"_xludf.x\")");
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Error(CellError::Name));
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=EOMONTH()&CONCAT(\"_xludf.x\")");
    assert!(app.commit_edit(0, 0, false, false));
    assert_eq!(formula(&app), "_xludf.EOMONTH()&_xludf.CONCAT(\"_xludf.x\")");
}

#[test]
fn turkish_interface_retains_its_canonical_formula_fallback() {
    let mut app = app();
    app.run("app.language.set", json!({"code":"tr-TR"})).unwrap();
    assert_eq!(app.ui.language, Language::Tr);
    assert!(enter(&mut app, "=SUM(1.5,2.25)"));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SUM(1.5,2.25)");
    assert!(!enter(&mut app, "=TOPLA(1;2)"));
    let restored: UiState = serde_json::from_str(&serde_json::to_string(&app.ui).unwrap()).unwrap();
    assert_eq!(restored.language, Language::Tr);
}

/// Czech entry: Czech names (`KDYŽ`, `SUMA`, `PRAVDA`), `;` and the decimal comma; stored English.
#[test]
fn czech_entry_uses_czech_names_and_stores_english() {
    use gridcraft_engine::formula::FormulaLocale;
    assert_eq!(Language::Cs.formula_locale(), FormulaLocale::Cs);
    let mut app = app();
    app.run("app.language.set", json!({"language":"cs"})).unwrap();
    assert!(enter(&mut app, "=když(PRAVDA;SUMA(1,5;2,25);0)"));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(3.75));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=KDYŽ(PRAVDA;SUMA(1,5;2,25);0)");
    assert!(app.commit_edit(0, 0, false, false));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    // A typed boolean is one too.
    assert!(enter(&mut app, "nepravda"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Bool(false));
}

/// German entry: German names (`WENN`, `SUMME`, `WAHR`), `;`, the decimal comma and German numbers.
#[test]
fn german_entry_uses_german_names_and_stores_english() {
    use gridcraft_engine::formula::FormulaLocale;
    assert_eq!(Language::De.formula_locale(), FormulaLocale::De);
    let mut app = app();
    app.run("app.language.set", json!({"language":"de"})).unwrap();
    assert!(enter(&mut app, "=wenn(WAHR;SUMME(1,5;2,25);0)"));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(3.75));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=WENN(WAHR;SUMME(1,5;2,25);0)");
    assert!(app.commit_edit(0, 0, false, false));
    assert!(enter(&mut app, "1.234,5"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(1234.5));
    assert!(enter(&mut app, "falsch"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Bool(false));
}

/// French entry: French names, `;`, the decimal comma and French numbers; stored English.
#[test]
fn french_entry_uses_french_names_and_stores_english() {
    use gridcraft_engine::formula::FormulaLocale;
    assert_eq!(Language::Fr.formula_locale(), FormulaLocale::Fr);
    let mut app = app();
    app.run("app.language.set", json!({"language":"fr"})).unwrap();
    assert!(enter(&mut app, "=si(VRAI;SOMME(1,5;2,25);0)"));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(3.75));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SI(VRAI;SOMME(1,5;2,25);0)");
    assert!(app.commit_edit(0, 0, false, false));
    assert!(enter(&mut app, "1 234,5"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(1234.5));
    assert!(enter(&mut app, "faux"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Bool(false));
}

/// Italian entry: Italian names, `;`, the decimal comma and Italian numbers; stored English.
#[test]
fn italian_entry_uses_italian_names_and_stores_english() {
    use gridcraft_engine::formula::FormulaLocale;
    assert_eq!(Language::It.formula_locale(), FormulaLocale::It);
    let mut app = app();
    app.run("app.language.set", json!({"language":"it"})).unwrap();
    assert!(enter(&mut app, "=se(VERO;SOMMA(1,5;2,25);0)"));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(3.75));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SE(VERO;SOMMA(1,5;2,25);0)");
    assert!(app.commit_edit(0, 0, false, false));
    assert!(enter(&mut app, "1.234,5"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(1234.5));
    assert!(enter(&mut app, "falso"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Bool(false));
}

/// Polish entry: Polish names, `;`, the decimal comma and Polish numbers; stored English.
#[test]
fn polish_entry_uses_polish_names_and_stores_english() {
    use gridcraft_engine::formula::FormulaLocale;
    assert_eq!(Language::Pl.formula_locale(), FormulaLocale::Pl);
    let mut app = app();
    app.run("app.language.set", json!({"language":"pl"})).unwrap();
    assert!(enter(&mut app, "=jeżeli(PRAWDA;SUMA(1,5;2,25);0)"));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(3.75));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=JEŻELI(PRAWDA;SUMA(1,5;2,25);0)");
    assert!(app.commit_edit(0, 0, false, false));
    assert!(enter(&mut app, "1 234,5"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(1234.5));
    assert!(enter(&mut app, "fałsz"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Bool(false));
}

#[test]
fn ukrainian_entry_uses_english_names_with_semicolons_and_the_decimal_comma() {
    use gridcraft_engine::formula::FormulaLocale;
    assert_eq!(Language::Uk.formula_locale(), FormulaLocale::Semicolon);
    assert_eq!(Language::En.formula_locale(), FormulaLocale::En);
    assert_eq!(Language::Es.formula_locale(), FormulaLocale::Es);
    let mut app = app();
    app.run("app.language.set", json!({"language":"uk"})).unwrap();
    assert!(enter(&mut app, "=IF(TRUE;SUM(1,5;2,25);0)"));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(3.75));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=IF(TRUE;SUM(1,5;2,25);0)");
    assert!(app.commit_edit(0, 0, false, false));
    assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)");
    // Constants follow the same region and its decimal comma.
    assert!(enter(&mut app, "-1,5"));
    assert_eq!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(-1.5));
    // Back in English the stored formula shows the file syntax.
    app.run("app.language.set", json!({"language":"en"})).unwrap();
    assert!(enter(&mut app, "=SUM(1.5,2)"));
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SUM(1.5,2)");
}

/// The display region is per thread. Two apps on one thread, in Spanish and in English, each
/// show values in their own region however their frames interleave, and a frame leaves the
/// thread's region as it found it.
#[test]
fn apps_sharing_a_thread_show_values_in_their_own_region() {
    use egui_kittest::kittest::Queryable as _;
    use gridcraft_engine::display::{region, set_region};
    let harness = |language: &str| {
        let mut a = app();
        a.run("cell.set", json!({"cell":"A1","input":"1234.5"})).unwrap();
        a.run("app.language.set", json!({"language": language})).unwrap();
        set_region(gridcraft_engine::core::region::lookup("en-US"));
        crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut SheetApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            a,
        )
    };
    let mut spanish = harness("es");
    let mut english = harness("en");
    for _ in 0..2 {
        spanish.run_steps(2);
        assert!(spanish.query_by_label("1234,5").is_some(), "Spanish formula bar");
        assert_eq!(region(), gridcraft_engine::core::region::lookup("en-US"), "a Spanish frame leaves the thread in en-US");
        english.run_steps(2);
        assert!(english.query_by_label("1234.5").is_some(), "English formula bar");
    }
    set_region(gridcraft_engine::core::region::lookup("uk-UA"));
    english.run_steps(1);
    assert_eq!(region(), gridcraft_engine::core::region::lookup("uk-UA"));
    set_region(gridcraft_engine::core::region::lookup("en-US"));
}

/// Starting an edit outside a frame (the control channel, tests) still fills the editor in
/// the app's region, so committing the untouched draft keeps the same date.
#[test]
fn an_edit_begun_outside_a_frame_reads_back_as_the_same_date() {
    use gridcraft_engine::display::set_region;
    let mut a = app();
    a.run("cell.set", json!({"cell":"A1","input":"3/4/2026"})).unwrap();
    a.run("app.language.set", json!({"language": "es"})).unwrap();
    let cell = |a: &SheetApp| a.session.active().unwrap().wb.active().unwrap().cell(CellRef::new(0, 0)).unwrap().value.clone();
    let before = cell(&a);
    set_region(gridcraft_engine::core::region::lookup("en-US"));
    a.begin_edit(None, false);
    assert_eq!(a.editor.as_ref().unwrap().text, "04/03/2026");
    assert!(a.commit_edit(0, 0, false, false));
    assert_eq!(cell(&a), before);
    set_region(gridcraft_engine::core::region::lookup("en-US"));
}

/// Catalan, Galician and Basque type the Spanish names, as Excel in Spain does; the file keeps
/// the English names.
#[test]
fn languages_of_spain_type_the_spanish_function_names() {
    use gridcraft_engine::formula::FormulaLocale;
    for code in ["ca", "gl", "eu"] {
        let language = Language::parse(code).unwrap();
        assert_eq!(language.formula_locale(), FormulaLocale::Es, "{code}");
        let mut app = app();
        app.run("app.language.set", json!({"language": code})).unwrap();
        assert!(enter(&mut app, "=SI(VERDADERO;SUMA(1,5;2,25);0)"), "{code}");
        assert_eq!(formula(&app), "IF(TRUE,SUM(1.5,2.25),0)", "{code}");
        app.begin_edit(None, true);
        assert_eq!(app.editor.as_ref().unwrap().text, "=SI(VERDADERO;SUMA(1,5;2,25);0)", "{code}");
    }
}

/// Numbers and dates typed in the interface region (the workbook itself stays en-US) are read the
/// way the interface writes them, not as en-US text.
#[test]
fn typed_numbers_and_dates_follow_the_interface_region_not_the_workbook() {
    for code in ["es", "de"] {
        let mut app = app();
        app.run("app.language.set", json!({"language": code})).unwrap();
        let value = |app: &SheetApp| app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0));
        assert!(enter(&mut app, "1.234,5"), "{code}");
        assert_eq!(value(&app), Value::Number(1234.5), "{code}");
        assert!(enter(&mut app, "31/12/2026"), "{code}");
        // 31 can only be a day, so a month-first reading would leave text.
        assert!(matches!(value(&app), Value::Number(n) if n > 40_000.0), "{code}: {:?}", value(&app));
    }
}

/// Catalan and Ukrainian type the decimal comma and day-first dates too: 05/03/2026 and 05.03.2026
/// are 5 March, which a month-first reading would turn into 3 May.
#[test]
fn catalan_and_ukrainian_typed_numbers_and_dates_read_day_first() {
    for (code, number, date) in [("ca", "1.234,5", "05/03/2026"), ("uk", "1 234,5", "05.03.2026"), ("es", "1234,5", "05/03/2026")] {
        let mut app = app();
        app.run("app.language.set", json!({"language": code})).unwrap();
        let value = |app: &SheetApp| app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0));
        assert!(enter(&mut app, number), "{code}");
        assert_eq!(value(&app), Value::Number(1234.5), "{code}");
        assert!(enter(&mut app, date), "{code}");
        let Value::Number(march) = value(&app) else { panic!("{code}: {:?}", value(&app)) };
        assert!(enter(&mut app, "03/05/2026".replace('/', &date[2..3]).as_str()), "{code}");
        let Value::Number(may) = value(&app) else { panic!("{code}: {:?}", value(&app)) };
        assert!(may > march, "{code}: day-first reading puts 5 March before 3 May");
    }
}

/// "Use English function names" keeps the region's separators and stores English as before.
#[test]
fn english_function_names_option_keeps_the_separators() {
    use gridcraft_engine::formula::FormulaLocale;
    let mut app = app();
    app.run("app.language.set", json!({"language":"es"})).unwrap();
    assert!(enter(&mut app, "=SUMA(1,5;2)"));
    assert_eq!(app.run("options.englishFunctionNames", json!({"on": true})).unwrap(), json!({"on": true}));
    assert_eq!(app.ui.formula_locale(), FormulaLocale::Semicolon);
    app.begin_edit(None, true);
    assert_eq!(app.editor.as_ref().unwrap().text, "=SUM(1,5;2)");
    assert!(app.commit_edit(0, 0, false, false));
    assert!(enter(&mut app, "=IF(TRUE;AVERAGE(1;2);0)"));
    assert_eq!(formula(&app), "IF(TRUE,AVERAGE(1,2),0)");
    // The Spanish names are not read while the option is on.
    assert!(enter(&mut app, "=PROMEDIO(1;2)"));
    assert_ne!(app.session.active().unwrap().wb.active().unwrap().value(CellRef::new(0, 0)), Value::Number(1.5));
    // The preference persists, and a ui.json without it reads as off.
    let state: UiState = serde_json::from_str(&serde_json::to_string(&app.ui).unwrap()).unwrap();
    assert!(state.english_function_names);
    let old: UiState = serde_json::from_str(r#"{"language":"es"}"#).unwrap();
    assert!(!old.english_function_names);
    // Toggling without `on` turns it back off.
    assert_eq!(app.run("options.englishFunctionNames", json!({})).unwrap(), json!({"on": false}));
    assert_eq!(app.ui.formula_locale(), FormulaLocale::Es);
    // An English-region language stays English.
    assert_eq!(Language::En.formula_locale_with(true), FormulaLocale::En);
}
