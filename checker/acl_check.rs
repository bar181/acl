//! Optional ACL text check, version 1.8. Standard library only. Same results as acl_check.py.
//! Build: rustc -O acl_check.rs      Use: ./acl_check SOURCE OUTPUT
//! Exit:  0 PASS (no finding), 1 HOLD (any finding, a warning too), 2 wrong use.
//! It fails closed: when in doubt, it does not pass. Meaning is never assessed.
//! Copyright (c) 2026 Bradley Ross. MIT License.
use std::{collections::HashSet, env, fs, process::exit};

const NEGATIONS: &[&str] = &[
    "not", "no", "never", "none", "nobody", "nothing", "neither", "nor", "without", "cannot",
    "unless", "until", "til", "dont", "doesnt", "didnt", "isnt", "wasnt", "hasnt", "havent",
    "wont", "cant",
];
const HEDGES: &[&str] = &[
    "may",
    "might",
    "could",
    "about",
    "approximately",
    "roughly",
    "probably",
    "possibly",
    "likely",
    "perhaps",
    "maybe",
    "seems",
    "estimated",
    "around",
];
const UNITS: &str = " % ‰ ° °C °F K s ms µs ns min h d wk yr m cm mm µm nm km ft mi g mg µg ng \
kg lb oz L mL µL l ml mol mmol µmol M mM µM nM Pa kPa MPa GPa bar mbar atm psi J kJ MJ cal kcal \
W kW MW GW Wh kWh MWh V mV kV A mA Hz kHz MHz GHz N kN B KB MB GB TB bit ppm ppb x \
thousand million billion trillion USD EUR GBP CAD JPY seconds minutes hours days weeks months years ";
const MONTHS: &[&str] = &[
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const SIGNS: &str = "-−+";
const OPS: [(&str, &str); 9] = [
    ("<=", "<="),
    (">=", ">="),
    ("<", "<"),
    (">", ">"),
    ("≤", "<="),
    ("≥", ">="),
    ("≠", "!="),
    ("≈", "~"),
    ("~", "~"),
];
const PHRASES: [(&str, &str); 21] = [
    ("no more than", "<="),
    ("no less than", ">="),
    ("at least", ">="),
    ("at most", "<="),
    ("more than", ">"),
    ("greater than", ">"),
    ("less than", "<"),
    ("fewer than", "<"),
    ("up to", "<="),
    ("above", ">"),
    ("over", ">"),
    ("below", "<"),
    ("under", "<"),
    ("about", "~"),
    ("approximately", "~"),
    ("around", "~"),
    ("roughly", "~"),
    ("max", "<="),
    ("maximum", "<="),
    ("min", ">="),
    ("minimum", ">="),
];
const SKIP: &[&str] = &[
    "is", "was", "were", "are", "be", "been", "has", "had", "have", "of", "at", "in", "on", "for",
    "to", "by", "the", "a", "an", "and", "equals",
];
const SUPER: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹";

/// A number: (negative, digits, exponent), place of the last digit, unit, comparison,
/// the word that names it, and the text as written.
type Value = ((bool, String, i64), i64, String, String, String, String);
type Number = (bool, String, i64, i64, String);

fn space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

fn digit(c: Option<&char>) -> bool {
    c.is_some_and(char::is_ascii_digit)
}

/// Separate prose from code. Returns (prose, code, all fences closed). Code stays exact.
fn split(text: &str) -> (String, Vec<String>, bool) {
    let (mut prose, mut code) = (String::new(), vec![]);
    let mut fence: Option<(usize, Vec<&str>)> = None;
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let t = line.trim_matches(space);
        let run = t.chars().take_while(|c| *c == '`').count();
        if let Some((size, body)) = fence.as_mut() {
            if run >= *size && run == t.chars().count() {
                code.push(body.join("\n"));
                fence = None;
            } else {
                body.push(line);
            }
        } else if run >= 3 && !t[run..].contains('`') {
            fence = Some((run, vec![]));
        } else {
            let parts: Vec<&str> = line.split('`').collect();
            for (i, part) in parts.iter().enumerate() {
                if i % 2 == 1 && i + 1 < parts.len() {
                    code.push(part.to_string());
                    prose.push(' ');
                } else {
                    prose.push_str(part);
                    prose.push(' ');
                }
            }
            prose.push('\n');
        }
    }
    (prose, code, fence.is_none())
}

/// `^-3` or `⁻³` at t[i]. Returns (exponent, end).
fn power(t: &[char], i: usize) -> Option<(i64, usize)> {
    let (mut sign, mut j) = (1, i);
    let read = |a: usize, b: usize, f: &dyn Fn(char) -> u32| {
        t[a..b].iter().fold(0i64, |n, c| n * 10 + f(*c) as i64)
    };
    if t.get(j) == Some(&'^') {
        j += 1;
        if t.get(j).is_some_and(|c| "-−+".contains(*c)) {
            sign = if t[j] == '+' { 1 } else { -1 };
            j += 1;
        }
        let k = j + t[j..].iter().take_while(|c| c.is_ascii_digit()).count();
        let ok = j < k && k <= j + 6;
        return ok.then(|| (sign * read(j, k, &|c| c.to_digit(10).unwrap()), k));
    }
    if t.get(j) == Some(&'⁻') {
        sign = -1;
        j += 1;
    }
    let k = j + t[j..].iter().take_while(|c| SUPER.contains(**c)).count();
    let up = |c: char| SUPER.chars().position(|s| s == c).unwrap() as u32;
    (j < k && k <= j + 6).then(|| (sign * read(j, k, &up), k))
}

/// One number at the start of t: (negative, digits, exponent, place, rest).
fn number(t: &[char]) -> Option<Number> {
    let (mut i, mut negative) = (0, false);
    if t.first().is_some_and(|c| SIGNS.contains(*c)) {
        negative = t[0] != '+';
        i = 1;
    }
    let (mut whole, mut fraction) = (String::new(), String::new());
    while i < t.len() {
        if t[i].is_ascii_digit() {
            whole.push(t[i]);
            i += 1;
        } else if t[i] == ','
            && !whole.is_empty()
            && t.len() >= i + 4
            && (1..4).all(|k| digit(t.get(i + k)))
            && !digit(t.get(i + 4))
        {
            i += 1;
        } else {
            break;
        }
    }
    if t.get(i) == Some(&'.') && digit(t.get(i + 1)) {
        i += 1;
        while digit(t.get(i)) {
            fraction.push(t[i]);
            i += 1;
        }
    }
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let mut exponent = 0;
    if t.get(i).is_some_and(|c| *c == 'e' || *c == 'E') {
        let (mut j, mut sign) = (i + 1, 1);
        if t.get(j).is_some_and(|c| "-−+".contains(*c)) {
            sign = if t[j] == '+' { 1 } else { -1 };
            j += 1;
        }
        let k = j + t[j..].iter().take_while(|c| c.is_ascii_digit()).count();
        if j < k && k <= j + 6 && !t.get(k).is_some_and(|c| c.is_alphabetic()) {
            let n: i64 = t[j..k].iter().collect::<String>().parse().unwrap();
            exponent = sign * n;
            i = k;
        }
    }
    for mark in ["×10", "x10", "*10", "·10"] {
        let m: Vec<char> = mark.chars().collect();
        if t.len() >= i + 3 && t[i..i + 3] == m[..] {
            if let Some((p, end)) = power(t, i + 3) {
                exponent = p;
                i = end;
                break;
            }
        }
    }
    let place = exponent - fraction.chars().count() as i64;
    let all = whole + &fraction;
    let digits = all.trim_start_matches('0');
    let kept = digits.trim_end_matches('0');
    let size = if kept.is_empty() {
        0
    } else {
        place + (digits.len() - kept.len()) as i64
    };
    let rest: String = t[i..].iter().collect();
    Some((
        negative && !kept.is_empty(),
        kept.to_string(),
        size,
        place,
        rest,
    ))
}

fn read(text: &str) -> Option<Number> {
    number(&text.chars().collect::<Vec<_>>())
}

fn clean(word: &str) -> &str {
    word.trim_start_matches(|c| "([{\"'“‘".contains(c))
        .trim_end_matches(|c| ".,;:!?)]}\"'”’".contains(c))
}

fn unit(word: &str) -> Option<String> {
    let word = word.replace('μ', "µ").replace("^2", "²").replace("^3", "³");
    if word.to_lowercase() == "percent" {
        return Some("%".into());
    }
    let listed = !word.contains(' ') && UNITS.contains(&format!(" {word} "));
    let marked = word.contains(|c| "/°µΩ²³%".contains(c)) || MONTHS.contains(&word.as_str());
    let ok = !word.is_empty() && !word.contains(|c: char| c.is_ascii_digit()) && (listed || marked);
    ok.then_some(word)
}

fn has_digit(t: &str) -> bool {
    t.contains(|c: char| c.is_ascii_digit())
}

/// Numbers, and identifiers that hold a digit.
fn values(prose: &str) -> (Vec<Value>, Vec<String>) {
    let (mut found, mut names): (Vec<Value>, Vec<String>) = (vec![], vec![]);
    for line in prose.split('\n') {
        let mut words: Vec<&str> = line.split(space).filter(|w| !w.is_empty()).collect();
        if let Some(first) = words.first() {
            let n = first.chars().count();
            let body = first.trim_end_matches(['.', ')']);
            if (first.ends_with('.') || first.ends_with(')'))
                && n <= 4
                && body.chars().count() == n - 1
                && body.chars().all(|c| c.is_ascii_digit())
            {
                words.remove(0); // a list number is not a value
            }
        }
        let (mut before, mut op, mut k): (Vec<String>, String, usize) = (vec![], String::new(), 0);
        let mut waiting: Vec<usize> = vec![];
        while k < words.len() {
            let raw = words[k];
            let mut w = clean(raw);
            let start = k;
            k += 1;
            if let Some((_, o)) = OPS.iter().find(|(m, _)| *m == w) {
                op = o.to_string();
                continue;
            }
            if w == "=" {
                op.clear();
                continue;
            }
            for (mark, o) in OPS {
                if let Some(rest) = w.strip_prefix(mark).filter(|r| read(r).is_some()) {
                    op = o.to_string();
                    w = rest;
                    break;
                }
            }
            let money = w.chars().next().filter(|c| "$€£¥".contains(*c));
            let body = money.map_or(w, |m| &w[m.len_utf8()..]);
            let found_number = read(body);
            let plain = |n: &Number| {
                let next = n.4.chars().next();
                let joined = next.is_some_and(|c| SIGNS.contains(c) || c == '–');
                next.is_some_and(|c| c.is_ascii_digit()) || (!joined && has_digit(&n.4))
            };
            let Some(first) = found_number.filter(|n| !plain(n)) else {
                if has_digit(w) {
                    names.push(w.to_string());
                } else {
                    before.push(w.to_lowercase());
                }
                if raw.ends_with(['.', ';', '!', '?']) {
                    before.clear();
                    op.clear();
                }
                continue;
            };
            let mut rest = first.4.clone();
            let mut parts = vec![first];
            let after: String = rest.chars().skip(1).collect();
            if rest.starts_with(|c| SIGNS.contains(c) || c == '–') {
                if let Some(second) = read(&after) {
                    if has_digit(&second.4) {
                        names.push(w.to_string());
                        continue;
                    }
                    rest = second.4.clone();
                    parts.push(second);
                }
            }
            let times = words
                .get(k)
                .is_some_and(|x| ["×", "x", "·", "*"].contains(x));
            if rest.is_empty() && times && k + 1 < words.len() {
                let ten: Vec<char> = clean(words[k + 1]).chars().collect();
                if ten.starts_with(&['1', '0']) {
                    if let Some((p, _)) = power(&ten, 2).filter(|f| f.1 == ten.len()) {
                        let n = parts.last_mut().unwrap();
                        n.2 += p;
                        n.3 += p;
                        k += 2;
                    }
                }
            }
            let mut name = if !rest.is_empty() {
                unit(&rest).unwrap_or(rest)
            } else if let Some(u) = words.get(k).and_then(|x| unit(clean(x))) {
                k += 1;
                u
            } else {
                String::new()
            };
            if let Some(m) = money {
                name = format!("{m} {name}").trim().to_string();
            }
            if op.is_empty() {
                for size in [3, 2, 1] {
                    if before.len() < size {
                        continue;
                    }
                    let phrase = before[before.len() - size..].join(" ");
                    if let Some((_, o)) = PHRASES.iter().find(|(p, _)| *p == phrase) {
                        op = o.to_string();
                        before.truncate(before.len() - size);
                        break;
                    }
                }
            }
            let subject = before.iter().rev().find(|b| !SKIP.contains(&b.as_str()));
            let subject = subject
                .filter(|s| !s.is_empty() && s.chars().all(char::is_alphabetic))
                .cloned()
                .unwrap_or_default();
            let text = clean(&words[start..k].join(" ")).to_string();
            if !name.is_empty() {
                // `12 to 15 m` and `5, 10 and 15 mg`: the unit belongs to every number.
                for j in waiting.drain(..) {
                    found[j].2 = name.clone();
                }
            }
            let count = parts.len();
            for n in parts {
                let key = (n.0, n.1, n.2);
                found.push((
                    key,
                    n.3,
                    name.clone(),
                    op.clone(),
                    subject.clone(),
                    text.clone(),
                ));
            }
            let after: Vec<&str> = words[k..].iter().take(2).map(|x| clean(x)).collect();
            let at = |i: usize| after.get(i).copied().unwrap_or("");
            let joined = ["to", "and", "or", "-", "–"].contains(&at(0)) && read(at(1)).is_some();
            let listed = words[k - 1].ends_with(',') && read(at(0)).is_some();
            if name.is_empty() && (joined || listed) {
                waiting.extend(found.len() - count..found.len());
            } else {
                waiting.clear();
            }
            before.clear();
            op.clear();
        }
    }
    (found, names)
}

fn flat(text: &str) -> String {
    let t = text
        .replace(['\u{201c}', '\u{201d}'], "\"")
        .replace('\u{2019}', "'");
    t.split(space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn quotes(text: &str) -> Vec<String> {
    let parts: Vec<&str> = text.split('"').collect();
    let inner = parts
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == 1 && i + 1 < parts.len());
    inner.map(|(_, q)| q.to_string()).collect()
}

fn count(prose: &str, list: &[&str]) -> usize {
    let t = prose.to_lowercase().replace('\u{2019}', "'");
    t.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| list.contains(w) || (list.contains(&"not") && w.ends_with("n't")))
        .count()
}

fn brief(text: &str) -> String {
    let one = text
        .split(space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    match one.chars().count() {
        n if n <= 40 => one,
        _ => one.chars().take(37).collect::<String>() + "...",
    }
}

/// Compare ACL output with its source. Lines start with "error" or "warning".
pub fn compare(source: &str, output: &str) -> Vec<String> {
    let (src, source_code, _) = split(source);
    let (out, code, closed) = split(output);
    let mut found = vec![];
    if !closed {
        found.push("error FENCE_UNCLOSED".to_string());
    }
    for c in code.iter().filter(|c| !source_code.contains(c)) {
        found.push(format!("error PROTECTED_MISMATCH `{}`", brief(c)));
    }
    for c in source_code.iter().filter(|c| !code.contains(c)) {
        found.push(format!("warning PROTECTED_MISSING `{}`", brief(c)));
    }
    let text = flat(&src);
    let source_quotes = quotes(&text);
    // A quotation copies a whole source quotation, or source words that no quotation holds.
    let part = |q: &String| {
        !text.contains(q.as_str()) || source_quotes.iter().any(|x| x.contains(q.as_str()))
    };
    let new_quotes = quotes(&flat(&out));
    for q in new_quotes
        .iter()
        .filter(|q| !source_quotes.contains(q) && part(q))
    {
        found.push(format!("error PROTECTED_MISMATCH \"{}\"", brief(q)));
    }
    let ((mut have, names), (mut new, new_names)) = (values(&src), values(&out));
    if have.len() * new.len() > 4_000_000 {
        found.push("warning TOO_LONG too many values to pair; compare shorter parts".to_string());
        (have, new) = (vec![], vec![]);
    }
    let subjects: Vec<&String> = have
        .iter()
        .map(|v| &v.4)
        .filter(|s| !s.is_empty())
        .collect();
    let mut used = vec![false; have.len()];
    let same = |a: &Value, b: &Value| a.0 == b.0 && a.1 == b.1 && a.2 == b.2 && a.3 == b.3;
    for o in &new {
        let exact: Vec<usize> = (0..have.len()).filter(|k| same(o, &have[*k])).collect();
        let fit: Vec<usize> = exact
            .iter()
            .copied()
            .filter(|k| {
                let s = &have[*k].4;
                o.4.is_empty() || s.is_empty() || *s == o.4 || !subjects.contains(&&o.4)
            })
            .collect();
        if let Some(k) = fit.first().or(exact.first()) {
            used[*k] = true;
            // The source values for this name: was one of them moved, and was none kept?
            let mine: Vec<&Value> = have
                .iter()
                .filter(|s| fit.is_empty() && s.4 == o.4)
                .collect();
            let moved = mine.iter().any(|s| s.0 != o.0);
            if moved
                && !mine
                    .iter()
                    .any(|s| new.iter().any(|n| same(s, n) && n.4 == o.4))
            {
                found.push(format!(
                    "error ASSOCIATION_CHANGED {}: the source gives it to \"{}\"",
                    o.5, have[exact[0]].4
                ));
            }
            continue;
        }
        let free: Vec<usize> = (0..have.len()).filter(|k| !used[*k]).collect();
        let pick = free
            .iter()
            .find(|k| !o.4.is_empty() && have[**k].4 == o.4)
            .or_else(|| {
                free.iter()
                    .find(|k| have[**k].0 .1 == o.0 .1 && have[**k].0 .2 == o.0 .2)
            })
            .or_else(|| free.iter().find(|k| !o.2.is_empty() && have[**k].2 == o.2));
        let Some(&pick) = pick else {
            found.push(format!("error VALUE_ADDED {}", o.5));
            continue;
        };
        used[pick] = true;
        let s = &have[pick];
        if (&s.0 .1, s.0 .2) != (&o.0 .1, o.0 .2) {
            found.push(format!("error VALUE_CHANGED {} -> {}", s.5, o.5));
        } else if s.0 != o.0 {
            found.push(format!("error SIGN_CHANGED {} -> {}", s.5, o.5));
        } else if s.1 != o.1 {
            found.push(format!("error PRECISION_CHANGED {} -> {}", s.5, o.5));
        }
        if s.2 != o.2 {
            let percent = s.2.contains('%') || o.2.contains('%');
            let dates = MONTHS.contains(&s.2.as_str()) && MONTHS.contains(&o.2.as_str());
            let kind = match (percent, dates) {
                (true, _) => "PERCENTAGE_CHANGED",
                (_, true) => "DATE_CHANGED",
                _ => "UNIT_CHANGED",
            };
            found.push(format!("error {kind} {} -> {}", s.5, o.5));
        }
        if s.3 != o.3 {
            let soft = (s.3 == "~" || o.3 == "~") && (s.3.is_empty() || o.3.is_empty());
            let level = if soft { "warning" } else { "error" };
            let show = |op: &str| {
                if op.is_empty() {
                    "=".to_string()
                } else {
                    op.to_string()
                }
            };
            found.push(format!(
                "{level} OPERATOR_CHANGED {} {} -> {} {}",
                show(&s.3),
                s.5,
                show(&o.3),
                o.5
            ));
        }
    }
    for (k, s) in have.iter().enumerate() {
        if !used[k] && !new.iter().any(|o| same(s, o)) {
            found.push(format!("warning VALUE_MISSING {}", s.5));
        }
    }
    let unique = |list: &[String]| {
        let mut seen = HashSet::new();
        let first = list.iter().filter(|x| seen.insert(x.as_str()));
        first.cloned().collect::<Vec<String>>()
    };
    let (known, kept): (HashSet<&String>, HashSet<&String>) =
        (names.iter().collect(), new_names.iter().collect());
    for n in unique(&new_names).iter().filter(|n| !known.contains(n)) {
        found.push(format!("error VALUE_ADDED {n}"));
    }
    for n in unique(&names).iter().filter(|n| !kept.contains(n)) {
        found.push(format!("warning VALUE_MISSING {n}"));
    }
    for (code, list) in [("NEGATION_DROP", NEGATIONS), ("HEDGE_DROP", HEDGES)] {
        let (a, b) = (count(&src, list), count(&out, list));
        if b < a {
            found.push(format!("warning {code} source {a}, output {b}"));
        }
    }
    found
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let texts: Result<Vec<String>, _> = args.iter().map(fs::read_to_string).collect();
    let (2, Ok(texts)) = (args.len(), texts) else {
        eprintln!("use: acl_check SOURCE OUTPUT (two readable UTF-8 files)");
        exit(2);
    };
    let found = compare(&texts[0], &texts[1]);
    found.iter().for_each(|f| println!("{f}"));
    let verdict = if found.is_empty() { "PASS" } else { "HOLD" };
    println!("verdict {verdict}");
    println!("meaning UNASSESSED");
    exit(!found.is_empty() as i32);
}
