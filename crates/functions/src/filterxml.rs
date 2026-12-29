//! FILTERXML: reads an XML text and selects with an XPath 1.0 subset.
//!
//! Own small parser (elements, attributes, text, CDATA, the five named entities and numeric
//! references; comments, processing instructions and a DOCTYPE are skipped, never fetched) and
//! the XPath forms spreadsheets use: absolute and relative paths with `/` and `//`, names, `*`,
//! `.`, `..`, `@attr`, `text()`, the predicates `[n]`, `[last()]`, `[@a]`, `[@a='v']`,
//! `[child]`, `[child='v']`, `[.='v']`, and `count(path)` at the top. Anything else is `#VALUE!`,
//! as is a document that is not well formed or a path that selects nothing.

use gridcraft_core::{Array, CellError, Value};

const MAX_DEPTH: usize = 200;
const MAX_NODES: usize = 200_000;

enum Child {
    Elem(usize),
    Text(String),
}

struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    kids: Vec<Child>,
    parent: Option<usize>,
}

struct Doc {
    nodes: Vec<Node>,
}

type Res<T> = Result<T, CellError>;

fn bad<T>() -> Res<T> {
    Err(CellError::Value)
}

fn decode(s: &str) -> Res<String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        let Some(end) = tail.find(';') else { return bad() };
        let ent = &tail[..end];
        match ent {
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "amp" => out.push('&'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let code = if let Some(h) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                    u32::from_str_radix(h, 16).ok()
                } else if let Some(d) = ent.strip_prefix('#') {
                    d.parse::<u32>().ok()
                } else {
                    None
                };
                match code.and_then(char::from_u32) {
                    Some(c) => out.push(c),
                    None => return bad(),
                }
            }
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')
}

fn parse(src: &str) -> Res<Doc> {
    let b = src.trim_start_matches('\u{feff}');
    let mut doc = Doc { nodes: vec![Node { name: String::new(), attrs: vec![], kids: vec![], parent: None }] };
    let mut cur = 0usize;
    let mut depth = 0usize;
    let mut i = 0usize;
    let mut root_seen = false;
    while i < b.len() {
        let rest = &b[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            let Some(e) = r.find("-->") else { return bad() };
            i += 4 + e + 3;
        } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let Some(e) = r.find("]]>") else { return bad() };
            if cur == 0 {
                return bad();
            }
            doc.nodes[cur].kids.push(Child::Text(r[..e].to_string()));
            i += 9 + e + 3;
        } else if rest.starts_with("<?") {
            let Some(e) = rest.find("?>") else { return bad() };
            i += e + 2;
        } else if rest.starts_with("<!") {
            // DOCTYPE: skipped, with a bracketed internal subset; entities it declares are not used.
            let mut level = 0i32;
            let mut end = None;
            for (k, c) in rest.char_indices() {
                match c {
                    '[' => level += 1,
                    ']' => level -= 1,
                    '>' if level <= 0 => {
                        end = Some(k);
                        break;
                    }
                    _ => {}
                }
            }
            let Some(e) = end else { return bad() };
            i += e + 1;
        } else if let Some(r) = rest.strip_prefix("</") {
            let Some(e) = r.find('>') else { return bad() };
            let name = r[..e].trim();
            if cur == 0 || doc.nodes[cur].name != name {
                return bad();
            }
            cur = doc.nodes[cur].parent.unwrap_or(0);
            depth -= 1;
            i += 2 + e + 1;
        } else if rest.starts_with('<') {
            let (tag_len, name, attrs, empty) = parse_tag(rest)?;
            if cur == 0 {
                if root_seen {
                    return bad();
                }
                root_seen = true;
            }
            if doc.nodes.len() >= MAX_NODES || depth >= MAX_DEPTH {
                return bad();
            }
            let id = doc.nodes.len();
            doc.nodes.push(Node { name, attrs, kids: vec![], parent: Some(cur) });
            doc.nodes[cur].kids.push(Child::Elem(id));
            i += tag_len;
            if !empty {
                cur = id;
                depth += 1;
            }
        } else {
            let e = rest.find('<').unwrap_or(rest.len());
            let raw = &rest[..e];
            if cur == 0 {
                if !raw.trim().is_empty() {
                    return bad();
                }
            } else {
                let t = decode(raw)?;
                doc.nodes[cur].kids.push(Child::Text(t));
            }
            i += e;
        }
    }
    if cur != 0 || !root_seen {
        return bad();
    }
    Ok(doc)
}

/// Parses `<name a="1" b='2'>` or `<name/>`; returns (length, name, attributes, self-closing).
type Tag = (usize, String, Vec<(String, String)>, bool);

fn parse_tag(s: &str) -> Res<Tag> {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut k = 1;
    let start = k;
    while k < chars.len() && is_name_char(chars[k].1) {
        k += 1;
    }
    if k == start {
        return bad();
    }
    let name: String = chars[start..k].iter().map(|c| c.1).collect();
    let mut attrs: Vec<(String, String)> = Vec::new();
    loop {
        while k < chars.len() && chars[k].1.is_whitespace() {
            k += 1;
        }
        let Some(&(pos, c)) = chars.get(k) else { return bad() };
        if c == '>' {
            return Ok((pos + 1, name, attrs, false));
        }
        if c == '/' {
            return match chars.get(k + 1) {
                Some(&(p, '>')) => Ok((p + 1, name, attrs, true)),
                _ => bad(),
            };
        }
        let a0 = k;
        while k < chars.len() && is_name_char(chars[k].1) {
            k += 1;
        }
        if k == a0 {
            return bad();
        }
        let an: String = chars[a0..k].iter().map(|c| c.1).collect();
        while k < chars.len() && chars[k].1.is_whitespace() {
            k += 1;
        }
        if chars.get(k).map(|c| c.1) != Some('=') {
            return bad();
        }
        k += 1;
        while k < chars.len() && chars[k].1.is_whitespace() {
            k += 1;
        }
        let Some(&(_, q)) = chars.get(k) else { return bad() };
        if q != '"' && q != '\'' {
            return bad();
        }
        k += 1;
        let v0 = k;
        while k < chars.len() && chars[k].1 != q {
            k += 1;
        }
        if k >= chars.len() {
            return bad();
        }
        let raw: String = chars[v0..k].iter().map(|c| c.1).collect();
        k += 1;
        if attrs.iter().any(|(n, _)| *n == an) {
            return bad();
        }
        attrs.push((an, decode(&raw)?));
    }
}

impl Doc {
    fn string_value(&self, id: usize, out: &mut String) {
        for k in &self.nodes[id].kids {
            match k {
                Child::Text(t) => out.push_str(t),
                Child::Elem(e) => self.string_value(*e, out),
            }
        }
    }

    fn descendants(&self, id: usize, out: &mut Vec<usize>) {
        out.push(id);
        for k in &self.nodes[id].kids {
            if let Child::Elem(e) = k {
                self.descendants(*e, out);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Test {
    Name(String),
    Any,
    Attr(String),
    AnyAttr,
    Text,
    Dot,
    Parent,
}

#[derive(Clone, Debug)]
enum Pred {
    Index(usize),
    Last,
    HasAttr(String),
    AttrEq(String, String),
    HasChild(String),
    ChildEq(String, String),
    SelfEq(String),
}

#[derive(Clone, Debug)]
struct Step {
    deep: bool,
    test: Test,
    preds: Vec<Pred>,
}

struct Path {
    steps: Vec<Step>,
}

struct P<'a> {
    s: &'a [char],
    i: usize,
}

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }
    fn name(&mut self) -> Option<String> {
        let a = self.i;
        while self.peek().is_some_and(is_name_char) {
            self.i += 1;
        }
        (self.i > a).then(|| self.s[a..self.i].iter().collect())
    }
    fn literal(&mut self) -> Res<String> {
        let q = self.peek();
        if q != Some('\'') && q != Some('"') {
            return bad();
        }
        self.i += 1;
        let a = self.i;
        while self.peek().is_some_and(|c| Some(c) != q) {
            self.i += 1;
        }
        if self.peek().is_none() {
            return bad();
        }
        let v = self.s[a..self.i].iter().collect();
        self.i += 1;
        Ok(v)
    }
    fn keyword(&mut self, k: &str) -> bool {
        let n = k.chars().count();
        if self.s.len() >= self.i + n && self.s[self.i..self.i + n].iter().copied().eq(k.chars()) {
            self.i += n;
            true
        } else {
            false
        }
    }

    fn path(&mut self) -> Res<Path> {
        let mut steps = Vec::new();
        let mut deep = false;
        if self.eat('/') {
            deep = self.eat('/');
        }
        loop {
            steps.push(self.step(deep)?);
            if self.eat('/') {
                deep = self.eat('/');
            } else {
                break;
            }
        }
        Ok(Path { steps })
    }

    fn step(&mut self, deep: bool) -> Res<Step> {
        let test = if self.keyword("..") {
            Test::Parent
        } else if self.eat('.') {
            Test::Dot
        } else if self.eat('@') {
            if self.eat('*') { Test::AnyAttr } else { Test::Attr(self.name().ok_or(CellError::Value)?) }
        } else if self.keyword("text()") {
            Test::Text
        } else if self.eat('*') {
            Test::Any
        } else {
            Test::Name(self.name().ok_or(CellError::Value)?)
        };
        let mut preds = Vec::new();
        while self.eat('[') {
            self.ws();
            preds.push(self.pred()?);
            self.ws();
            if !self.eat(']') {
                return bad();
            }
        }
        Ok(Step { deep, test, preds })
    }

    fn pred(&mut self) -> Res<Pred> {
        if self.peek().is_some_and(|c| c.is_ascii_digit()) {
            let a = self.i;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
            let n: String = self.s[a..self.i].iter().collect();
            return n.parse::<usize>().map(Pred::Index).map_err(|_| CellError::Value);
        }
        if self.keyword("last()") {
            return Ok(Pred::Last);
        }
        if self.eat('@') {
            let n = self.name().ok_or(CellError::Value)?;
            self.ws();
            if self.eat('=') {
                self.ws();
                return Ok(Pred::AttrEq(n, self.literal()?));
            }
            return Ok(Pred::HasAttr(n));
        }
        if self.eat('.') {
            self.ws();
            if !self.eat('=') {
                return bad();
            }
            self.ws();
            return Ok(Pred::SelfEq(self.literal()?));
        }
        let n = self.name().ok_or(CellError::Value)?;
        self.ws();
        if self.eat('=') {
            self.ws();
            return Ok(Pred::ChildEq(n, self.literal()?));
        }
        Ok(Pred::HasChild(n))
    }
}

#[derive(Clone)]
enum Sel {
    Elem(usize),
    Text(String),
}

fn elem_children<'a>(doc: &'a Doc, id: usize) -> impl Iterator<Item = usize> + 'a {
    doc.nodes[id].kids.iter().filter_map(|k| if let Child::Elem(e) = k { Some(*e) } else { None })
}

fn pred_ok(doc: &Doc, id: usize, p: &Pred) -> bool {
    let n = &doc.nodes[id];
    match p {
        Pred::HasAttr(a) => n.attrs.iter().any(|(k, _)| k == a),
        Pred::AttrEq(a, v) => n.attrs.iter().any(|(k, x)| k == a && x == v),
        Pred::HasChild(c) => elem_children(doc, id).any(|e| doc.nodes[e].name == *c),
        Pred::ChildEq(c, v) => elem_children(doc, id).any(|e| {
            let mut s = String::new();
            doc.string_value(e, &mut s);
            doc.nodes[e].name == *c && s == *v
        }),
        Pred::SelfEq(v) => {
            let mut s = String::new();
            doc.string_value(id, &mut s);
            s == *v
        }
        Pred::Index(_) | Pred::Last => true,
    }
}

fn eval(doc: &Doc, path: &Path) -> Res<Vec<Sel>> {
    // The context starts at the document node, so `/a` and `a` both name the root element.
    let mut ctx: Vec<usize> = vec![0];
    let mut out: Vec<Sel> = Vec::new();
    let last = path.steps.len() - 1;
    for (si, step) in path.steps.iter().enumerate() {
        let mut next: Vec<usize> = Vec::new();
        let mut terminal: Vec<Sel> = Vec::new();
        for &c in &ctx {
            let mut sources = Vec::new();
            if step.deep {
                doc.descendants(c, &mut sources);
            } else {
                sources.push(c);
            }
            for s in sources {
                match &step.test {
                    Test::Dot => next.push(s),
                    Test::Parent => {
                        if let Some(p) = doc.nodes[s].parent {
                            next.push(p);
                        }
                    }
                    Test::Name(_) | Test::Any => {
                        let mut cands: Vec<usize> = elem_children(doc, s)
                            .filter(|&e| match &step.test {
                                Test::Name(n) => doc.nodes[e].name == *n,
                                _ => true,
                            })
                            .collect();
                        for p in &step.preds {
                            cands = match p {
                                Pred::Index(n) => n.checked_sub(1).and_then(|k| cands.get(k)).map(|&e| vec![e]).unwrap_or_default(),
                                Pred::Last => cands.last().map(|&e| vec![e]).unwrap_or_default(),
                                _ => cands.into_iter().filter(|&e| pred_ok(doc, e, p)).collect(),
                            };
                        }
                        next.extend(cands);
                    }
                    Test::Attr(a) => {
                        if si != last || !step.preds.is_empty() {
                            return bad();
                        }
                        terminal.extend(doc.nodes[s].attrs.iter().filter(|(k, _)| k == a).map(|(_, v)| Sel::Text(v.clone())));
                    }
                    Test::AnyAttr => {
                        if si != last || !step.preds.is_empty() {
                            return bad();
                        }
                        terminal.extend(doc.nodes[s].attrs.iter().map(|(_, v)| Sel::Text(v.clone())));
                    }
                    Test::Text => {
                        if si != last || !step.preds.is_empty() {
                            return bad();
                        }
                        terminal.extend(doc.nodes[s].kids.iter().filter_map(|k| match k {
                            Child::Text(t) if !t.trim().is_empty() => Some(Sel::Text(t.clone())),
                            _ => None,
                        }));
                    }
                }
            }
        }
        if si == last {
            out = if terminal.is_empty() { next.into_iter().map(Sel::Elem).collect() } else { terminal };
            // `.`/`..` leave the document node itself out of the result.
            out.retain(|s| !matches!(s, Sel::Elem(0)));
        } else {
            ctx = next;
        }
    }
    Ok(out)
}

fn to_value(s: String) -> Value {
    let t = s.trim();
    if !t.is_empty()
        && t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        && let Ok(n) = t.parse::<f64>()
        && n.is_finite()
    {
        return Value::from(n);
    }
    Value::from(s)
}

/// `FILTERXML(xml, xpath)`.
pub(crate) fn filterxml(xml: &str, xpath: &str) -> Res<Value> {
    let doc = parse(xml)?;
    let chars: Vec<char> = xpath.trim().chars().collect();
    let mut p = P { s: &chars, i: 0 };
    let counting = p.keyword("count(");
    let path = p.path()?;
    if counting {
        p.ws();
        if !p.eat(')') {
            return bad();
        }
    }
    p.ws();
    if p.i != chars.len() {
        return bad();
    }
    let sel = eval(&doc, &path)?;
    if counting {
        return Ok(Value::from(sel.len() as f64));
    }
    let mut vals: Vec<Value> = sel
        .into_iter()
        .map(|s| match s {
            Sel::Text(t) => to_value(t),
            Sel::Elem(e) => {
                let mut t = String::new();
                doc.string_value(e, &mut t);
                to_value(t)
            }
        })
        .collect();
    match vals.len() {
        0 => bad(),
        1 => Ok(vals.remove(0)),
        _ => Array::new(vals.len(), 1, vals).map(|a| Value::Array(a.into())).ok_or(CellError::Value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: &str = r#"<?xml version="1.0"?><shop><item id="a" kind="x"><name>Pen</name><price>1.5</price></item><item id="b"><name>Ink &amp; Co</name><price>20</price></item><!-- c --><note><![CDATA[<raw>]]></note></shop>"#;

    fn text(v: Res<Value>) -> String {
        match v {
            Ok(Value::Text(t)) => t.to_string(),
            other => panic!("{other:?}"),
        }
    }

    fn col(v: Res<Value>) -> Vec<Value> {
        match v {
            Ok(Value::Array(a)) => {
                assert_eq!(a.cols, 1);
                a.data.clone()
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn selects_text_numbers_and_attributes() {
        assert_eq!(text(filterxml(X, "//item[1]/name")), "Pen");
        assert_eq!(filterxml(X, "//item[@id='b']/price"), Ok(Value::from(20.0)));
        assert_eq!(text(filterxml(X, "//item[last()]/name")), "Ink & Co");
        assert_eq!(text(filterxml(X, "/shop/item[1]/@id")), "a");
        assert_eq!(text(filterxml(X, "//note")), "<raw>");
        assert_eq!(text(filterxml(X, "//item[price='20']/name")), "Ink & Co");
        assert_eq!(text(filterxml(X, "//item[@kind]/name/text()")), "Pen");
    }

    #[test]
    fn many_matches_make_a_column_and_count_counts() {
        let names = col(filterxml(X, "//item/name"));
        assert_eq!(names.len(), 2);
        assert_eq!(filterxml(X, "count(//item)"), Ok(Value::from(2.0)));
        assert_eq!(text(filterxml(X, "//price[.='20']/../@id")), "b");
    }

    #[test]
    fn bad_input_is_value_error() {
        assert_eq!(filterxml("<a>", "//a"), Err(CellError::Value));
        assert_eq!(filterxml("<a></b>", "//a"), Err(CellError::Value));
        assert_eq!(filterxml("<a/>", "//zzz"), Err(CellError::Value));
        assert_eq!(filterxml("<a/>", "//a["), Err(CellError::Value));
        assert_eq!(filterxml("<a>&nope;</a>", "//a"), Err(CellError::Value));
        assert_eq!(filterxml("<a/><b/>", "//a"), Err(CellError::Value));
        let deep = "<a>".repeat(MAX_DEPTH + 5);
        assert_eq!(filterxml(&deep, "//a"), Err(CellError::Value));
    }
}
