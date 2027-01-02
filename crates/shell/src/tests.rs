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
        Ok(()) | Err(Stop::Return(_)) => {
            Ok(sh.var("r").cloned().unwrap_or(Value::Str(format!("status {}", sh.status))))
        }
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
        ("fn f { }", "1: fn: expected '(' right after 'f'"),
        ("return 1", "1: return: only inside fn"),
        ("if (true) { fn f() { } }", "1: fn: only at the top level"),
        ("fn f(a, a) { }", "1: fn: parameter 'a' appears twice"),
        ("fn f(a) { }\nf()", "2: f: expected 1 arguments, got 0"),
        ("fn f() { echo }\nlet r = f()", "2: f: returned no value"),
        ("fn f() {\n  let x = 1 / 0\n}\nf()", "2: division by zero"),
        ("nope(1)", "1: unknown function 'nope'"),
        ("text.join(1)", "1: no kit 'text'; add: import text"),
        ("echo | len(1)", "1: a function can only start a pipeline"),
        ("export let x = 1", "1: export: only a .kit can export"),
        ("import \"a-b.kit\"", "1: import: 'a-b' cannot be used as a name"),
        ("object data note { }", "1: object: expected a name with a capital first letter"),
        ("object data N { ref: String }", "1: object: 'ref' belongs to resource objects"),
        ("object resource N { a: Int }", "1: object: a resource needs the field ref: String"),
        ("object data N { a: Int }\nN({a: \"1\"})", "2: N.a: expected Int, got String"),
        ("object data N { a: Int }\nN({a: 1, b: 2})", "2: N: unknown field 'b'"),
        ("object data N { a: Int }\nN({})", "2: N: missing field 'a'"),
        ("split(\"a\", \"\")", "1: split: the separator is empty"),
        ("int(\"4x\")", "1: int: not a whole number: '4x'"),
        ("if (1) { }", "1: expected a Bool condition, got Int"),
        ("let r = 1 < 2 < 3", "1: comparisons cannot be chained; use 'and'"),
        ("filter\n", "1: filter: expected a condition, e.g. size > 1024"),
        ("echo a | | echo b", "1: missing command"),
    ] {
        assert_eq!(run(&format!("{src}\n")), Err(want.into()), "{src}");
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

#[test]
fn functions() {
    assert_eq!(run("fn add(a, b) { return a + b }\nlet r = add(1, 2) * 2"), int(6));
    assert_eq!(run("fn fact(n) { if (n < 2) { return 1 }\nreturn n * fact(n - 1) }\nlet r = fact(10)"), int(3628800));
    // A function reads outer variables but its own `let` stays inside.
    assert_eq!(run("let r = 1\nfn f() { let r = r + 1\nreturn r }\nlet got = f()\nlet r = [r, got]"), Ok(Value::List(vec![Value::Int(1), Value::Int(2)])));
    // Names of a function body are unknown after it, so `ls` style commands still parse.
    assert_eq!(run("fn f(echo) { return echo }\nlet r = echo hi"), text("hi"));
    assert_eq!(run("fn f() { return echo hi | cat-nope }\nf()"), text("status 127"));
    assert_eq!(run("fn f() {"), Err("incomplete".into()));
    assert_eq!(run("fn f() { exit 4 }\nlet x = f()"), Err("exit 4".into()));
    assert_eq!(names("fn big(min) { return filter size > min }\nlet r = big(1KB) | filter name != \"c\""), ["b"]);
    assert_eq!(names("fn is(n) { return n == \"b\" }\nlet r = filter is(name)"), ["b"]);
    assert_eq!(run("let r = \"<${trim(\" x \")}>\""), text("<x>"));
    assert_eq!(run("let r = len(split(\"a,b,\", \",\") + [1])"), int(4));
    assert_eq!(run("let r = int(\" 42 \") + len(\"\u{e7}a\")"), int(44));
}

#[test]
fn object_templates() {
    let note = "object data Note { title: String, size: Int }\nlet n = Note({size: 3, title: \"x\"})\n";
    assert_eq!(run(&format!("{note}let r = \"${{n.kind}} ${{n.title}} ${{n.size}}\"")), text("Note x 3"));
    let list = format!("{note}fn all() {{ return [n] }}\nlet r = all() | filter size > 2 | show");
    assert_eq!(run(&list), text("size=3\ttitle=x"));
    // A pipe out of the object shell carries only the reference.
    let disk = "object resource Disk { ref: String, size: Int }\nlet d = [Disk({ref: \"disk:a\", size: 3})]\n";
    let out = std::env::temp_dir().join(format!("chitin-ref-{}", std::process::id()));
    let src = format!("{disk}$d > \"{}\"", out.display().to_string().replace('\\', "/"));
    assert_eq!(run(&src), text("status 0"));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "disk:a\n");
    std::fs::remove_file(out).unwrap();
}
