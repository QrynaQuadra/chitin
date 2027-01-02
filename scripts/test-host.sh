#!/usr/bin/env bash
# End-to-end checks of shell + tools on the build host (WSL/Linux), no QEMU needed.
set -euo pipefail
source "$(dirname "$0")/common.sh"

BIN="$CARGO_TARGET_DIR/$TARGET/${PROFILE:-release}"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
mkdir "$T/bin" "$T/w"
for b in shell ls cat cp mv rm mkdir wc grep head tail find ps kill chmod ln touch sleep date df mount edit; do
  install -m 0755 "$BIN/$b" "$T/bin/$b"
done
ln -s shell "$T/bin/chitin-sh"
FAIL=0

# check <name> <expected output, stdout+stderr> <shell source> [expected exit code]
check() {
  local got code=0
  got="$(cd "$T/w" && PATH="$T/bin" HOME="$T" /usr/bin/timeout 10 "$T/bin/chitin-sh" -c "$3" 2>&1)" || code=$?
  got="${got//$T/T}"
  if [[ "$got" == "$2" && "$code" == "${4:-0}" ]]; then
    echo "[ OK ] $1"
  else
    printf '[FAIL] %s (exit %s)\n--- expected\n%s\n--- got\n%s\n' "$1" "$code" "$2" "$got"
    FAIL=1
  fi
}

printf 'one\ntwo\nthree\n' >"$T/w/b.txt"
echo small >"$T/w/a.txt"
head -c 5000 /dev/zero >"$T/w/big.bin"
mkdir -p "$T/w/dir/sub"
ln -s .. "$T/w/dir/sub/up"
ln -s missing "$T/w/dangling"
chmod 644 "$T"/w/*.*

check "north star" $'big.bin\t5000\tT/w/big.bin' 'ls | filter size > 4096 and size < 5001 | show'
check "empty filter result is fine" "" 'ls | filter size > 1GB | show'
check "open follows what is on screen" $'big.bin\nT/w/big.bin' 'ls > /dev/null
ls | filter name == "big.bin"
open 1'
check "ls -l" $'-rw-r--r--        6 a.txt' 'ls -l | grep a.txt'
check "ls keeps dangling links" "dangling" 'ls | grep dang'
check "ls error sets exit code" $'ls: nope: No such file or directory (os error 2)' 'ls nope' 1
check "object to external" "big.bin" 'ls | filter size > 4096 | grep bin'
check "paths survive cd" "T/w/a.txt" 'let x = ls a.txt
cd dir
echo ${x[1].path}'
check "external pipeline" "two" 'cat b.txt | head -n 2 | tail -n 1'
check "redirects" $'x\ny\nx' 'echo x>o.txt
echo y >> o.txt
cat o.txt
head -n 1 < o.txt
rm o.txt'
check "bad redirect is an error" "chitin: no/such: No such file or directory (os error 2)" 'echo x > no/such' 1
check "text capture" "[3]" 'let n = cat b.txt | grep -v zzz
let c = 0
for l in n { let c = c + 1 }
echo "[$c]"'
check "not found" "chitin: nope: command not found" 'nope' 127
check "script error stops with line" $'a\nchitin: -c:2: undefined variable \'zz\'' $'echo a\necho ${zz}\necho b' 1
check "parse error has line and column" "chitin: -c:2:4: expected '(', got 'x'" $'echo a\nif x { }' 1
check "focus and back" $'T/w/dir\nT/w' 'ls > /dev/null
focus dir
pwd
back
pwd'
check "cp onto itself keeps the file" $'cp: a.txt: cannot copy onto or into itself\nsmall' 'cp a.txt a.txt
cat a.txt'
check "cp into itself refuses" "cp: dir: cannot copy onto or into itself" 'cp -r dir dir/sub/new' 1
check "cp and mv" "small" 'cp a.txt c.txt
mv c.txt d.txt
cat d.txt
rm d.txt'
check "cp -r keeps links" $'copy/sub\ncopy/sub/up' 'cp -r dir copy
find copy
rm -r copy'
check "rm -r removes links, not their targets" $'rm: t: Directory not empty (os error 39)\nsmall\ndir/sub\ndir/sub/up' 'mkdir t
ln -s ../dir t/link
ln -s ../a.txt t/file
rm t
rm -r t
rm -f t
cat a.txt
find dir'
check "mkdir -p, touch and chmod" '-rwxr-xr-x        0 f' 'mkdir -p p/q/r
mkdir -p p/q/r
touch p/q/r/f
chmod 644 p/q/r/f
chmod +x p/q/r/f
ls -l p/q/r
rm -r p'
check "ln" $'small\nln: a.txt -> b.txt: File exists (os error 17)' 'ln a.txt hard
cat hard
rm hard
ln b.txt a.txt' 1
printf 'a\xffb\nc\n' >"$T/w/raw"
check "head, tail and grep keep damaged text" "$(printf 'a\xffb\na\xffb\nc\na\xffb')" 'head -n 1 raw
tail -n 2 raw
grep b raw'
rm "$T/w/raw"
check "wildcards" $'a.txt b.txt\n*.txt a*\ndir/sub/up\n.hid' 'echo *.txt
echo "*.txt" '"'a*'"'
echo d*/s?b/*
touch .hid
echo .h*
rm .hid'
check "no match is an error" $'chitin: no file matches *.zip (quote it if it is text)\ngo on' 'rm *.zip
echo go on'
check "a file called -r is no option" './-r' 'touch ./-r
echo *-r
rm ./-*'
check "find -name" './a.txt' 'find . -name "a?t*t"'
check "errors to a file" $'out\nls: nope: No such file or directory (os error 2)\nchitin: nope: command not found' 'echo out 2> err
ls nope 2> err
nope 2>> err
cat err
rm err'
check "errors join the output" $'cat: nope: No such file or directory (os error 2)' 'cat nope 2>&1 | grep -v zzz | tail -n 1'
check "2>&1 follows a file" $'cat: nope: No such file or directory (os error 2)' 'cat nope > both 2>&1
cat both
rm both'
check "2 as a word" "2 a2" 'echo 2 a2'
check "env" $'CHITIN_X=1\nCHITIN_X=1\n       0' 'env CHITIN_X=1 Y=2
env | grep CHITIN_X
chitin-sh -c env | grep CHITIN_X
env -u CHITIN_X
env | grep CHITIN_X | wc -l'
check "env refuses bad names" $'chitin: env: expected NAME=value, got \'X\'\nchitin: env: cannot use \'=1\'' 'env X
env =1' 1
check "exit keeps the last status" "chitin: nope: command not found" 'nope
exit' 127
check "exit after success" "" 'nope 2> /dev/null
echo ok > /dev/null
exit'
check "df and mount" $'/' 'for m in df | filter path == "/" and size > 0 { echo ${m.path} }
if (mount | grep "on / type" > /dev/null) { } else { echo no root }'
check "edit needs a terminal" "edit: needs a terminal: Not a tty (os error 25)" 'edit a.txt < b.txt' 1
cp "$ROOT"/lib/chitin/kits/*.kit "$T/w/"
check "the script in the README" "shell: 1" 'import fs
fn large(dir) { return fs.files(dir) | filter size > 1MB }
for f in large("../bin") { if (f.name == "shell") { echo "${f.name}: ${f.size / 1MB}" } }'
rm "$T"/w/*.kit
check "find ends on a link loop" $'dir/sub\ndir/sub/up' 'find dir'
seq 60000 >"$T/w/big.txt"
check "no deadlock on big text" "   60000" 'let s = cat big.txt
echo $s | cat | cat | wc -l'
check "closed pipe is quiet" $'1\n1\n1\n1' 'grep 1 big.txt | head -n 1
cat big.txt | head -n 1
head -n 50000 big.txt | head -n 1
tail -n 60000 big.txt | head -n 1'
check "grep reports a missing file" $'grep: nope: No such file or directory (os error 2)\nsmall' 'grep small nope a.txt' 2
check "grep on a directory ends" 'grep: dir: Is a directory (os error 21)' 'grep x dir' 2
check "tail -n 0" "" 'tail -n 0 b.txt'

# /dev/shm is a different file system than the temp directory.
O="$(mktemp -d /dev/shm/chitin.XXXXXX)"
trap 'chmod -R u+w "$T" "$O"; rm -rf "$T" "$O"' EXIT
mkdir -p "$T/w/tree/sub"
echo data >"$T/w/tree/sub/run"
chmod 750 "$T/w/tree/sub/run"
touch -d @1580702706 "$T/w/tree/sub/run"
ln -s sub/run "$T/w/tree/link"
echo old >"$O/a.txt"
check "mv across disks" "" "mv tree $O
mv a.txt $O"
want="750 1580702706|sub/run|small|a.txt tree"
got="$(stat -c '%a %Y' "$O/tree/sub/run")|$(readlink "$O/tree/link")|$(cat "$O/a.txt")|$(ls -A "$O" | xargs)"
if [[ "$got" == "$want" && ! -e "$T/w/a.txt" && ! -e "$T/w/tree" ]]; then
  echo "[ OK ] mv keeps modes, times and links"
else
  printf '[FAIL] mv result\n%s\n%s\n' "$want" "$got"
  FAIL=1
fi
mkdir "$O/full" "$T/w/full"
touch "$O/full/keep"
mkdir "$T/w/up"
mkdir "$T/w/up/full"
check "mv fails on a full directory" "mv: up/full: Directory not empty (os error 39)" "mv up/full $O" 1
if [[ -d "$T/w/up/full" && "$(ls -A "$O" | xargs)" == "a.txt full tree" ]]; then
  echo "[ OK ] and keeps the source, without debris"
else
  echo "[FAIL] mv left debris"
  FAIL=1
fi

sleep 1000 &
VICTIM=$!
check "ps makes objects" "sleep sleeping" "for p in ps | filter pid == $VICTIM { echo \${p.name} \${p.state} }"
check "ps | filter | kill" "" "ps | filter pid == $VICTIM and name == \"sleep\" | kill"
code=0
wait "$VICTIM" || code=$?
if [[ "$code" == 143 ]]; then echo "[ OK ] the process got SIGTERM"; else echo "[FAIL] wait: $code"; FAIL=1; fi
check "kill without matches" "" 'ps | filter name == "no-such-process" | kill'
check "kill refuses groups" $'kill: 0: not a process id\nkill: abc: not a process id' 'kill 0 abc' 1
check "kill refuses files" "chitin: -c:1: kill: needs processes from ps" 'ls | kill' 1
check "kill reports a missing process" "kill: 999999999: No such process (os error 3)" 'kill -9 999999999' 1

cp "$ROOT/examples/hello.chi" "$T/w/hello.chi"
sed -i "s#/bin/chitin-sh#$T/bin/chitin-sh#; s# /bin # $T/bin #" "$T/w/hello.chi"
chmod +x "$T/w/hello.chi"
check "hello.chi" "$(printf 'hello from Chitin\nfiles over 1KB: 23, first: cat\ncountdown 3\ncountdown 2\ncountdown 1\nshell found\nshell\t%s\tT/bin/shell' "$(stat -c %s "$T/bin/shell")")" './hello.chi'

K="$T/w/kits"
mkdir "$K"
cp "$ROOT"/lib/chitin/kits/*.kit "$K/"
cat >"$K/a.kit" <<'KIT'
import b
import "b.kit"
export let big = 2KB
let hidden = 1
fn secret() { return hidden }
export fn two() { return secret() + b.one() }
export fn broken() {
  return 1 / 0
}
KIT
echo 'export fn one() { return 1 }' >"$K/b.kit"
echo 'import y' >"$K/x.kit"
echo 'import x' >"$K/y.kit"
echo 'echo side effect' >"$K/cmd.kit"
echo 'let = 1' >"$K/bad.kit"
echo 'import "kits/a.kit"
echo $x' >"$T/w/outer.chi"
check "kit functions and values" $'2\n2048' 'import "kits/a.kit"
echo ${a.two()}
let x = a.big
echo $x'
check "kit names are private" "chitin: -c:2: kit 'a' exports no function 'secret'" 'import "kits/a.kit"
a.secret()' 1
check "kit values are private" "chitin: -c:2: kit 'a' exports no value 'hidden'" 'import "kits/a.kit"
echo ${a.hidden}' 1
check "kit error names both lines" "chitin: -c:2: T/w/kits/a.kit:8: division by zero" 'import "kits/a.kit"
a.broken()' 1
check "circular import" "chitin: -c:1: T/w/kits/x.kit:1: T/w/kits/y.kit:1: circular import: T/w/kits/x.kit -> T/w/kits/y.kit -> T/w/kits/x.kit" 'import "kits/x.kit"' 1
check "kit with a command" "chitin: -c:1: T/w/kits/cmd.kit:1: a .kit holds only import, let, fn and object" 'import "kits/cmd.kit"' 1
check "kit with a syntax error" "chitin: -c:1: T/w/kits/bad.kit:1:5: let: expected a variable name" 'import "kits/bad.kit"' 1
check "missing kit" "chitin: -c:1: import: no kit 'nope' (looked for nope.kit, /lib/chitin/kits/nope.kit)" 'import nope' 1
check "endless recursion is an error" "chitin: -c:1: f: calls are nested too deeply" 'fn f(n) { return f(n + 1) }
f(1)' 1
deep="$(printf '(%.0s' {1..55})f(n)$(printf ')%.0s' {1..55})"
check "endless recursion in deep expressions" "chitin: -c:1: f: calls are nested too deeply" "fn f(n) { return $deep }
f(1)" 1
check "endless recursion through a pipeline" "chitin: -c:1: f: calls are nested too deeply" 'fn f(n) { if (true) { f(n) | filter f(n) } }
f(1)' 1
check "function status and output" $'inside\nls: bad: No such file or directory (os error 2)' 'fn f() {
echo inside
ls bad
}
f()' 1
check "text.kit" $'a-b-3\ntrue false true false\nx..y\n3' 'import "kits/text.kit"
echo ${text.join(["a", "b", 3], "-")}
echo ${text.contains("chitin", "iti")} ${text.contains("a", "b")} ${text.starts_with("chitin", "chi")} ${text.starts_with("chitin", "hi")}
echo ${text.replace("x--y", "-", ".")}
echo ${len(text.words(" one  two	three "))}'
check "fs.kit" $'one\ntwo\n2\nb.txt\ndir\n14' 'import "kits/fs.kit"
fs.write("new.txt", "one")
fs.append("new.txt", "two")
echo ${fs.read("new.txt")}
echo ${len(fs.lines("new.txt"))}
rm new.txt
fs.files(".") | filter name == "b.txt"
fs.dirs(".") | filter name == "dir"
let small = ls b.txt
echo ${fs.total(small)}'
code=0
got="$(cd / && PATH="$T/bin" "$T/bin/chitin-sh" "$T/w/outer.chi" 2>&1)" || code=$?
if [[ "$code" == 0 ]]; then echo "[ OK ] imports start at the script, not at the current directory"; else echo "[FAIL] outer.chi: $got"; FAIL=1; fi
code=0
got="$("$T/bin/chitin-sh" "$K/a.kit" 2>&1)" || code=$?
if [[ "$code" == 1 && "$got" == *"are modules, not scripts" ]]; then echo "[ OK ] a kit does not run"; else echo "[FAIL] a.kit: $got"; FAIL=1; fi
rm -r "$K" "$T/w/outer.chi"

got="$(cd "$T/w" && printf 'if (true) {\necho multi\n}\nlet x = 4\necho $x\nbad)\nexit 5\n' | PATH="$T/bin" "$T/bin/shell" 2>&1)" && code=0 || code=$?
if [[ "$code" == 5 && "$got" == *multi* && "$got" == *"> 4"* ]]; then
  echo "[ OK ] interactive blocks, variables, exit code"
else
  printf '[FAIL] interactive (exit %s)\n%s\n' "$code" "$got"
  FAIL=1
fi
python3 "$ROOT/scripts/test-tty.py" "$T/bin" || FAIL=1
exit "$FAIL"
