# Chitin Script (`.chi`)

Run with `chitin-sh script.chi`, `chitin-sh -c 'text'`, or a `#!/bin/chitin-sh` first line. The interactive shell accepts the same language. Full example: `examples/hello.chi`.

```text
let big = ls /bin | filter size > 1MB      # list of objects
for f in big { echo "${f.name}: ${f.size}" }
$big | filter name != "molt" | show        # back into a pipeline

let text = cat /etc/chitin/network.toml    # external output is text
for line in text { echo "> $line" }

let i = 3
while (i > 0) { let i = i - 1 }

if (grep eth0 /etc/chitin/network.toml > /dev/null) { echo found } else { echo missing }
```

## Names

- In expressions (`let`, `if`, `while`, `filter`, `${…}`) write the bare name: `i + 1`, `f.size`.
- In commands and strings write `$name` or `${expression}`. Single quotes keep text as is.
- `$last` is the list printed most recently, `$pick` the selection. Indices start at 1: `$last[2].path`.

## Types and operators

`Int`, `String`, `Bool`, `List`, `Map`, and objects from `ls` (`name`, `path`, `size`, `mode`, `kind`), `molt list` (`name`, `version`, `source`, `channel`), `service list` (`docs/services.md`) and `ps` (`pid`, `parent`, `name`, `state`, `memory`, `command`).

`== != < <= > >=`, `+ - * /`, `and or not`. `KB`, `MB`, `GB` multiply by 1024. Types are never converted silently.

After `filter` and `pick where`, `>` compares. Everywhere else it redirects.

## Errors

- A failing command sets the exit status and the script goes on. Use it as a condition to react.
- A script error (syntax, unknown name or field, wrong type) stops with exit code 1:
  `chitin: script.chi:4:7: message` for syntax, `chitin: script.chi:4: message` at run time.
- `exit n` ends the script; otherwise its exit code is that of the last command.

`fn`, `import` and `.kit` modules belong to Phase 3.6.
