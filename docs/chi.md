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

## Files and redirection

- `*` is any text and `?` one character: `ls *.txt`, `rm /tmp/a?.log`. Quotes keep them as text: `grep "*" notes.txt`. Files that start with a dot need a pattern with a dot. Without a match the command does not run.
- `> file`, `>> file` and `< file` as usual. `2> file` and `2>> file` take the error messages, `2>&1` sends them where the output goes.
- `env NAME=value` sets a variable for the programs you start, `env -u NAME` removes it, `env` shows all.

## Names

- In expressions (`let`, `if`, `while`, `filter`, `${…}`) write the bare name: `i + 1`, `f.size`.
- In commands and strings write `$name` or `${expression}`. Single quotes keep text as is.
- `$last` is the list printed most recently, `$pick` the selection. Indices start at 1: `$last[2].path`.

## Types and operators

`Int`, `String`, `Bool`, `List`, `Map`, and objects from `ls` (`name`, `path`, `size`, `mode`, `kind`), `molt list` (`name`, `version`, `source`, `channel`), `service list` (`docs/services.md`), `df` (`name`, `path`, `type`, `size`, `used`, `free`) and `ps` (`pid`, `parent`, `name`, `state`, `memory`, `command`).

`== != < <= > >=`, `+ - * /`, `and or not`. `KB`, `MB`, `GB` multiply by 1024. Types are never converted silently.

After `filter` and `pick where`, `>` compares. Everywhere else it redirects.

## Errors

- A failing command sets the exit status and the script goes on. Use it as a condition to react.
- A script error (syntax, unknown name or field, wrong type) stops with exit code 1:
  `chitin: script.chi:4:7: message` for syntax, `chitin: script.chi:4: message` at run time.
- `exit n` ends the script. Without a number, or at the end of the script, the exit code is that of the last command.

## Functions

```text
fn big(dir, min) { return ls $dir | filter size > min }

big("/bin", 1MB) | show            # a call can start a pipeline
for f in big("/bin", 1MB) { echo ${f.name} }
echo ${len(big("/bin", 1MB))}
```

- No space before `(`. Arguments are expressions: `big("/bin", 1MB)`, not `big(/bin, 1MB)`.
- `return` takes an expression or a pipeline. Output of commands inside goes to the screen; only the returned value goes on.
- A function reads outer variables. Its own `let` never changes them.
- In `filter`, fields win over variables with the same name. Write `filter name == $name` for the variable.
- A call as a command sets the exit status like a command: that of the last command inside.

Built in: `len(x)`, `split(text, by)`, `trim(text)`, `int(text)`, `exists(path)`. `+` also joins lists.

## Kits (`.kit`)

A kit holds `import`, `let`, `fn` and `object`. `export` makes a name visible outside.

```text
# disks.kit
export let limit = 100MB
export fn full(dir) { return ls $dir | filter size > limit }
```

```text
import disks                 # disks.kit next to this file, then /lib/chitin/kits
import "lib/disks.kit"       # relative to this file
disks.full("/var/log") | show
echo ${disks.limit}
```

- In the interactive shell and with `-c`, "next to this file" is the current directory.
- A kit loads once per process. After a change, start a new shell.
- Circular imports are an error. Errors inside a kit show the line of the script, then the line of the kit.

Supplied kits:

| Kit | Functions |
|-----|-----------|
| `text` | `lines(s)`, `words(s)`, `join(list, by)`, `contains(s, part)`, `starts_with(s, part)`, `replace(s, from, to)` |
| `fs` | `read(path)`, `lines(path)`, `write(path, content)`, `append(path, content)`, `files(dir)`, `dirs(dir)`, `total(list)` |

Example: `examples/import-demo.chi`.

## Object templates

```text
object data Note { title: String, size: Int }
object resource Disk { ref: String, size: Int }

let n = Note({title: "x", size: 3})
```

- Field types: `String`, `Int`, `Bool`. Missing, extra or wrong fields are errors.
- A **resource** stands for something live. It must have `ref`, and a pipe to a program carries only `ref`.
- Template names start with a capital. System kinds (`process`, `service`, …) do not, so a script cannot make an object that `kill` or `service` accepts.
