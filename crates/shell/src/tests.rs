use std::collections::BTreeMap;

use crate::exec::{Shell, Stop};
use crate::ir::{parse_jsonl, Envelope};
use crate::value::Value;

fn entry(name: &str, size: i64) -> Envelope {
    Envelope {
        kind: "dir-entry".into(),
        fields: BTreeMap::from([
            ("name".into(), Value::Str(name.into())),
            ("path".into(), Value::Str(format!("/t/{name}"))),
            ("size".into(), Value::Int(size)),
        ]),
        children: Vec::new(),
    }
}

/// Run `src` against a listing of a(10), b(2000), c(3000) and return variable `r`.
fn run(src: &str) -> Result<Value, String> {
    let mut sh = Shell::default();
    sh.last = vec![entry("a", 10), entry("b", 2000), entry("c", 3000)];
    match sh.run(src) {
        Ok(()) => Ok(sh.vars.remove("r").unwrap_or(Value::Str(format!("status {}", sh.status)))),
        Err(Stop::Interrupted) => Err("interrupted".into()),
        Err(Stop::Exit(code)) => Err(format!("exit {code}")),
        Err(Stop::Error { incomplete: true, .. }) => Err("incomplete".into()),
        Err(Stop::Error { line, msg, .. }) => Err(format!("{line}: {msg}")),
    }
}

fn text(s: &str) -> Result<Value, String> {
    Ok(Value::Str(s.into()))
}

fn int(n: i64) -> Result<Value, String> {
    Ok(Value::Int(n))
}

fn names(src: &str) -> Vec<String> {
    match run(src) {
        Ok(Value::List(items)) => items
            .iter()
            .map(|v| match v {
                Value::Obj(e) => e.str("name").unwrap().to_string(),
                v => panic!("{src}: not an object: {v:?}"),
            })
            .collect(),
        other => panic!("{src}: {other:?}"),
    }
}

#[test]
fn words_and_quotes() {
    assert_eq!(run("let r = echo a   b"), text("a b"));
    assert_eq!(run("let r = echo 'a   b' \"c  | d\" e\\ f"), text("a   b c  | d e f"));
    assert_eq!(run("let r = echo x#y # comment"), text("x#y"));
    assert_eq!(run("let r = echo \"\" z"), text(" z"));
    assert_eq!(run("let n = 7\nlet r = echo $n \"<${n + 1}>\" '$n' \\$n"), text("7 <8> $n $n"));
    assert_eq!(run("let r = echo [$CHITIN_UNSET_VAR]"), text("[]"));
    assert_eq!(run("echo 'open"), Err("incomplete".into()));
}

#[test]
fn expressions() {
    assert_eq!(run("let r = 1 + 2 * 3 - 8 / 4"), int(5));
    assert_eq!(run("let r = (1 + 2) * -3"), int(-9));
    assert_eq!(run("let r = 50MB"), int(50 * 1024 * 1024));
    assert_eq!(run("let r = not 1 == 2 and 3 >= 3 or false"), Ok(Value::Bool(true)));
    assert_eq!(run("let x = [10, 20, 30]\nlet r = x[2]"), int(20));
    assert_eq!(run("let m = {a: 1, b: {c: \"deep\"}}\nlet r = m.b.c"), text("deep"));
    assert_eq!(run("let r = $last[2].size"), int(2000));
    assert_eq!(run("let r = \"n: ${$last[1].name}\""), text("n: a"));
}

#[test]
fn errors_are_loud() {
    for (src, want) in [
        ("let r = 1 == \"1\"", "1: cannot compare Int with String"),
        ("let r = 1 / 0", "1: division by zero"),
        ("let r = 9223372036854775807 + 1", "1: number overflow"),
        ("let r = $last[4]", "1: no item 4 in a list of 3 (1-based)"),
        ("let r = $last[0]", "1: no item 0 in a list of 3 (1-based)"),
        ("\n\necho $last", "3: cannot use a List as text"),
        ("for f in $last { echo $f }", "1: cannot use an object as text; pick a field, e.g. ${x.path}"),
        ("filter sise > 1", "1: no field or variable 'sise' (quote it if it is text)"),
        ("echo x | filter size > 1", "1: filter: needs objects, e.g. from ls"),
        ("filter size > 1 oops", "1: filter: unexpected text after the condition"),
        ("echo a && echo b", "1: '&&' is not supported; use if (command) { … }"),
        ("fn f { }", "1: 'fn' is not available before Phase 3.6"),
        ("if (1) { }", "1: expected a Bool condition, got Int"),
        ("let r = 1 < 2 < 3", "1: comparisons cannot be chained; use 'and'"),
        ("filter\n", "1: filter: expected a condition, e.g. size > 1024"),
        ("echo a | | echo b", "1: missing command"),
    ] {
        assert_eq!(run(src), Err(want.into()), "{src}");
    }
    let deep = format!("let r = {}1{}", "(".repeat(5000), ")".repeat(5000));
    assert_eq!(run(&deep), Err("1: nested too deeply".into()));
}

#[test]
fn filter_compares_instead_of_redirecting() {
    assert_eq!(names("let r = filter size > 1024"), ["b", "c"]);
    assert_eq!(names("let r = filter size>1KB and name != \"c\""), ["b"]);
    assert_eq!(names("let min = 2000\nlet r = filter size > min"), ["c"]);
    assert_eq!(names("let r = filter size > 1GB"), Vec::<String>::new());
    assert_eq!(names("let r = filter size > 5 | filter size < 2500"), ["a", "b"]);
}

#[test]
fn pick_and_open() {
    assert_eq!(names("let r = open 2"), ["b"]);
    assert_eq!(names("let r = open 2-3"), ["b", "c"]);
    assert_eq!(names("let r = open 3,1"), ["c", "a"]);
    assert_eq!(names("pick 1 3\nlet r = filter size > 0"), ["a", "c"]);
    assert_eq!(names("pick where size < 2500\nlet r = $pick"), ["a", "b"]);
    // Printing the selection must not renumber $last.
    assert_eq!(names("pick 3\nshow\nlet r = open 1"), ["a"]);
    assert_eq!(run("open 9"), text("status 1"));
    assert_eq!(run("open 3-2"), text("status 1"));
    assert_eq!(run("open 0"), text("status 1"));
}

#[test]
fn control_flow() {
    assert_eq!(run("let i = 0\nwhile (i < 5) { let i = i + 1 }\nlet r = i"), int(5));
    assert_eq!(run("let r = 0\nfor f in $last { let r = r + f.size }"), int(5010));
    assert_eq!(run("let r = 0\nfor f in filter size > 1KB { let r = r + 1 }"), int(2));
    assert_eq!(run("let r = \"\"\nfor l in \"a\nb\" { let r = l + r }"), text("ba"));
    let chain = "if (n == 1) { let r = \"one\" } else if (n == 2) { let r = \"two\" }\nelse { let r = \"many\" }";
    for (n, want) in [(1, "one"), (2, "two"), (3, "many")] {
        assert_eq!(run(&format!("let n = {n}\n{chain}")), text(want));
    }
    // A failed command or an empty object result is false, without failing the script.
    assert_eq!(run("if (no-such-command) { let r = 1 } else { let r = 2 }"), int(2));
    assert_eq!(run("if (filter size > 1GB) { let r = 1 } else { let r = 2 }"), int(2));
    assert_eq!(run("if (filter size > 1KB) { let r = 1 }"), int(1));
    assert_eq!(run("if (true) {\n echo }"), text("status 0"));
    assert_eq!(run("if (true) {\n"), Err("incomplete".into()));
    assert_eq!(run("if (true) { exit 3 }"), Err("exit 3".into()));
    assert_eq!(run("no-such-command"), text("status 127"));
}

#[test]
fn objects_from_json() {
    let line = r#"{"kind":"dir-entry","fields":{"name":"a}\"\u0001","size":99,"ok":true},"children":[{"kind":"x","fields":{}}]}"#;
    let e = &parse_jsonl(line).unwrap()[0];
    assert_eq!(e.str("name"), Some("a}\"\u{1}"));
    assert_eq!(e.fields["size"], Value::Int(99));
    assert_eq!(e.children[0].kind, "x");
    for bad in ["{", "[]", r#"{"kind":"a"}"#, r#"{"kind":"a","fields":{"n":[1]}}"#, r#"{"kind":"a","fields":{}} x"#] {
        assert!(parse_jsonl(bad).is_err(), "{bad}");
    }
}
