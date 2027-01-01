#!/usr/bin/env bash
# End-to-end checks of shell + tools on the build host (WSL/Linux), no QEMU needed.
set -euo pipefail
source "$(dirname "$0")/common.sh"

BIN="$CARGO_TARGET_DIR/$TARGET/${PROFILE:-release}"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
mkdir "$T/bin" "$T/w"
for b in shell ls cat cp mv rm mkdir wc grep head tail find; do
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

cp "$ROOT/examples/hello.chi" "$T/w/hello.chi"
sed -i "s#/bin/chitin-sh#$T/bin/chitin-sh#; s# /bin # $T/bin #" "$T/w/hello.chi"
chmod +x "$T/w/hello.chi"
check "hello.chi" "$(printf 'hello from Chitin\nfiles over 1KB: 13, first: cat\ncountdown 3\ncountdown 2\ncountdown 1\nshell found\nshell\t%s\tT/bin/shell' "$(stat -c %s "$T/bin/shell")")" './hello.chi'

got="$(cd "$T/w" && printf 'if (true) {\necho multi\n}\nlet x = 4\necho $x\nbad(\nexit 5\n' | PATH="$T/bin" "$T/bin/shell" 2>&1)" && code=0 || code=$?
if [[ "$code" == 5 && "$got" == *multi* && "$got" == *"> 4"* ]]; then
  echo "[ OK ] interactive blocks, variables, exit code"
else
  printf '[FAIL] interactive (exit %s)\n%s\n' "$code" "$got"
  FAIL=1
fi
exit "$FAIL"
