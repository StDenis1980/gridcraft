//! The captions a new PivotTable gets in a region's language: the row and column headers, the
//! Values caption, the Grand Total label and the name of a value field ("Suma de Importe").
//!
//! They are stored in the PivotTable when it is made (the value names and the caption attributes
//! of the file), as Excel stores them, so a file made in English keeps its English names whatever
//! the region is now and a GETPIVOTDATA that names a value field keeps finding it.
use gridcraft_core::Region;
use gridcraft_model::{PivotFunc, PivotTable};

/// One language's words: the captions, then the verb for each function as `(function, verb)`, and
/// how the verb joins the field name (`{verb} {field}` unless `by_field` says "{verb} {field}"
/// is written with the word for "by field" in the verb itself).
struct Words {
    row_labels: &'static str,
    column_labels: &'static str,
    values: &'static str,
    grand_total: &'static str,
    /// Verbs in this order: Sum, Count, Average, Max, Min, Product.
    verbs: [&'static str; 6],
}

fn words(region: &Region) -> Option<Words> {
    let w = |row_labels, column_labels, values, grand_total, verbs| Some(Words { row_labels, column_labels, values, grand_total, verbs });
    match region.tag.split('-').next().unwrap_or("") {
        // Galician and Basque have no table of their own yet: they keep the Spanish names, as they
        // did when their regions were Spain's.
        "es" | "gl" | "eu" => w(
            "Etiquetas de fila",
            "Etiquetas de columna",
            "Valores",
            "Total general",
            ["Suma de", "Cuenta de", "Promedio de", "Máx de", "Mín de", "Producto de"],
        ),
        "ca" => w(
            "Etiquetes de fila",
            "Etiquetes de columna",
            "Valors",
            "Total general",
            ["Suma de", "Recompte de", "Mitjana de", "Màx de", "Mín de", "Producte de"],
        ),
        "pt" => w(
            "Rótulos de Linha",
            "Rótulos de Coluna",
            "Valores",
            "Total Geral",
            ["Soma de", "Contagem de", "Média de", "Máx de", "Mín de", "Produto de"],
        ),
        "fr" => w(
            "Étiquettes de lignes",
            "Étiquettes de colonnes",
            "Valeurs",
            "Total général",
            ["Somme de", "Nombre de", "Moyenne de", "Max de", "Min de", "Produit de"],
        ),
        "it" => w(
            "Etichette di riga",
            "Etichette di colonna",
            "Valori",
            "Totale complessivo",
            ["Somma di", "Conteggio di", "Media di", "Max di", "Min di", "Prodotto di"],
        ),
        "de" => w(
            "Zeilenbeschriftungen",
            "Spaltenbeschriftungen",
            "Werte",
            "Gesamtergebnis",
            ["Summe von", "Anzahl von", "Mittelwert von", "Max von", "Min von", "Produkt von"],
        ),
        "uk" => w(
            "Підписи рядків",
            "Підписи стовпців",
            "Значення",
            "Загальний підсумок",
            ["Сума по полю", "Кількість по полю", "Середнє по полю", "Макс по полю", "Мін по полю", "Добуток по полю"],
        ),
        _ => None,
    }
}

/// The verb of `f` in the region's language, or `None` for English and for the functions Excel
/// captions with a word this table does not know (StdDev, Var, Distinct Count).
fn verb(region: &Region, f: PivotFunc) -> Option<&'static str> {
    let w = words(region)?;
    let i = match f {
        PivotFunc::Sum => 0,
        PivotFunc::Count | PivotFunc::CountNumbers => 1,
        PivotFunc::Average => 2,
        PivotFunc::Max => 3,
        PivotFunc::Min => 4,
        PivotFunc::Product => 5,
        _ => return None,
    };
    w.verbs.get(i).copied()
}

/// The automatic name of a value field in `region`'s language: `Suma de Importe`.
pub fn value_name(region: &Region, f: PivotFunc, field: &str) -> String {
    match verb(region, f) {
        Some(v) => format!("{v} {field}"),
        None => format!("{} of {field}", super::items::func_caption(f)),
    }
}

/// Every automatic name `field` can carry under `f`: the English one and the region's.
pub fn value_names(region: &Region, f: PivotFunc, field: &str) -> Vec<String> {
    let english = format!("{} of {field}", super::items::func_caption(f));
    let local = value_name(region, f, field);
    if local == english { vec![english] } else { vec![english, local] }
}

/// Gives a new PivotTable the region's captions. English regions and languages without a table
/// leave the captions unset, so they keep the defaults they have always had.
pub fn set_captions(pt: &mut PivotTable, region: &Region) {
    if let Some(w) = words(region) {
        pt.row_header_caption = Some(w.row_labels.into());
        pt.col_header_caption = Some(w.column_labels.into());
        pt.data_caption = Some(w.values.into());
        pt.grand_total_caption = Some(w.grand_total.into());
    }
}
