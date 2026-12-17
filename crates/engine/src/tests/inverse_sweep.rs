//! Each statistical inverse is checked against its distribution function over a grid of
//! probabilities and parameters: `DIST(INV(p)) = p`, and the inverse is monotone in `p`. Excel's
//! results are not needed for this; a wrong quantile breaks the identity.

use gridcraft_core::Value;
use serde_json::json;

use super::{s, v};

/// `(inverse call, distribution call, parameters)`: `{p}` is the probability, `{x}` the quantile.
const PAIRS: &[(&str, &str, &[&str])] = &[
    ("NORM.S.INV({p})", "NORM.S.DIST({x},TRUE)", &[""]),
    ("NORM.INV({p},{a},{b})", "NORM.DIST({x},{a},{b},TRUE)", &["0,1", "5,2", "-3,0.25"]),
    ("LOGNORM.INV({p},{a},{b})", "LOGNORM.DIST({x},{a},{b},TRUE)", &["0,1", "1,0.5"]),
    ("T.INV({p},{a})", "T.DIST({x},{a},TRUE)", &["1", "2", "5", "30"]),
    ("CHISQ.INV({p},{a})", "CHISQ.DIST({x},{a},TRUE)", &["1", "3", "10", "50"]),
    ("CHISQ.INV.RT({p},{a})", "CHISQ.DIST.RT({x},{a})", &["2", "7"]),
    ("F.INV({p},{a},{b})", "F.DIST({x},{a},{b},TRUE)", &["2,3", "5,10", "20,4"]),
    ("GAMMA.INV({p},{a},{b})", "GAMMA.DIST({x},{a},{b},TRUE)", &["0.5,1", "2,3", "9,0.5"]),
    ("BETA.INV({p},{a},{b})", "BETA.DIST({x},{a},{b},TRUE)", &["2,3", "0.5,0.5", "8,2"]),
];

const PROBABILITIES: &[f64] = &[1e-6, 0.001, 0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 0.999, 0.999_999];

fn fill(template: &str, p: f64, x: f64, params: &str) -> String {
    let mut parts = params.split(',');
    let a = parts.next().unwrap_or("");
    let b = parts.next().unwrap_or("");
    template.replace("{p}", &format!("{p:e}")).replace("{x}", &format!("{x:e}")).replace("{a}", a).replace("{b}", b)
}

fn number(s: &mut crate::Session, formula: &str) -> Option<f64> {
    s.execute("cell.set", json!({"cell": "A1", "input": format!("={formula}")})).ok()?;
    match v(s, "A1") {
        Value::Number(n) => Some(n),
        _ => None,
    }
}

#[test]
fn inverse_functions_undo_their_distribution_functions() {
    let mut session = s();
    let mut checked = 0;
    for (inv, dist, params) in PAIRS.iter() {
        for param in *params {
            let mut previous = f64::NEG_INFINITY;
            for &p in PROBABILITIES {
                let Some(x) = number(&mut session, &fill(inv, p, 0.0, param)) else {
                    panic!("{} gave no number", fill(inv, p, 0.0, param));
                };
                // The right-tail inverse falls as its probability rises.
                let rising = if inv.contains(".RT") { -x } else { x };
                assert!(rising >= previous, "{} is not monotone in p: {x}", fill(inv, p, 0.0, param));
                previous = rising;
                let back = number(&mut session, &fill(dist, p, x, param)).unwrap_or(f64::NAN);
                let want = p;
                assert!((back - want).abs() <= 1e-9_f64.max(want * 1e-6), "{}: {back} is not {want}", fill(dist, p, x, param));
                checked += 1;
            }
        }
    }
    assert!(checked > 100);
}

/// The annuity functions solve one equation for different unknowns, so each undoes another.
#[test]
fn annuity_functions_undo_each_other() {
    let mut session = s();
    let mut checked = 0;
    for rate in ["0.005", "0.03", "0.12", "-0.01"] {
        for (n, pv) in [("12", "1000"), ("60", "25000"), ("120", "-200000")] {
            for due in ["0", "1"] {
                let pmt = number(&mut session, &format!("PMT({rate},{n},{pv},0,{due})")).unwrap();
                let back_pv = number(&mut session, &format!("PV({rate},{n},{pmt:e},0,{due})")).unwrap();
                let pv_n: f64 = pv.parse().unwrap();
                assert!((back_pv - pv_n).abs() <= 1e-6 * pv_n.abs(), "PV({rate},{n},PMT) = {back_pv}, not {pv} (type {due})");
                let nper = number(&mut session, &format!("NPER({rate},{pmt:e},{pv},0,{due})"))
                    .unwrap_or_else(|| panic!("NPER({rate},{pmt:e},{pv},0,{due}) gave no number"));
                assert!((nper - n.parse::<f64>().unwrap()).abs() <= 1e-6, "NPER = {nper}, not {n} (rate {rate}, type {due})");
                // Excel's solver (and so ours) gives up from a far guess, so start near the answer.
                let guess = rate.parse::<f64>().unwrap() + 0.002;
                let solved = number(&mut session, &format!("RATE({n},{pmt:e},{pv},0,{due},{guess})"))
                    .unwrap_or_else(|| panic!("RATE({n},{pmt:e},{pv},0,{due}) for rate {rate} gave no number"));
                assert!((solved - rate.parse::<f64>().unwrap()).abs() <= 1e-7, "RATE = {solved}, not {rate} (n {n}, type {due})");
                // The payment splits into interest and principal.
                let split = number(&mut session, &format!("IPMT({rate},1,{n},{pv},0,{due})+PPMT({rate},1,{n},{pv},0,{due})-{pmt:e}")).unwrap();
                assert!(split.abs() <= 1e-6 * pmt.abs().max(1.0), "IPMT+PPMT differs from PMT by {split} (rate {rate}, n {n}, type {due})");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 24);
}
