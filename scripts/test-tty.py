#!/usr/bin/env python3
"""The interactive shell on a real pseudo terminal: test-tty.py <bin directory>."""
import os, pty, select, sys, tempfile, time

BIN = os.path.abspath(sys.argv[1])
HOME = tempfile.TemporaryDirectory()
failed = False


class Shell:
    def __init__(self):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(HOME.name)
            env = {"PATH": f"{BIN}:/usr/bin:/bin", "HOME": HOME.name}
            os.execve(f"{BIN}/shell", ["shell"], env)
        self.seen = ""
        self.wait("chitin> ")

    def wait(self, text):
        """Read until `text` appears after everything already matched."""
        end = time.time() + 8
        while text not in self.seen:
            left = end - time.time()
            if left <= 0 or not select.select([self.fd], [], [], left)[0]:
                raise AssertionError(f"no {text!r} in {self.seen!r}")
            try:
                self.seen += os.read(self.fd, 4096).decode("utf-8", "replace")
            except OSError:
                raise AssertionError(f"shell ended, no {text!r} in {self.seen!r}")
        before, _, self.seen = self.seen.partition(text)
        return before

    def type(self, text):
        os.write(self.fd, text.encode())

    def run(self, text, want):
        """Type a line; its output must be exactly `want`."""
        self.type(text + "\r")
        self.wait("\r\n")
        got = self.wait("chitin> ")
        assert got == want, f"{text!r}: {got!r} != {want!r}"

    def end(self):
        self.type("\x04")
        return os.waitstatus_to_exitcode(os.waitpid(self.pid, 0)[1])


def check(name, test):
    global failed
    sh = None
    try:
        sh = Shell()
        test(sh)
        code = sh.end()
        sh = None
        assert code in (0, 130), f"exit code {code}"
        print(f"[ OK ] {name}")
    except AssertionError as e:
        failed = True
        print(f"[FAIL] {name}: {e}")
    finally:
        if sh:
            os.kill(sh.pid, 9)
            os.waitpid(sh.pid, 0)


def interrupt(sh, command, ready=None):
    """Ctrl-C must end `command` and leave the shell usable."""
    sh.type(command + "\r")
    sh.wait("\r\n")
    if ready:
        sh.wait(ready)
    time.sleep(0.3)
    sh.type("\x03")
    sh.wait("chitin> ")
    sh.run("echo alive", "alive\r\n")


def jobs(sh):
    interrupt(sh, "cat")
    interrupt(sh, "sleep 100")
    interrupt(sh, "sleep 100 | cat | sleep 100")
    interrupt(sh, "while (true) { }")
    interrupt(sh, "while (true) { sleep 100 }")
    interrupt(sh, "for i in [1, 2] { echo go; sleep 100 }", "go")
    interrupt(sh, "chitin-sh -c 'while (true) { sleep 100 }'")
    interrupt(sh, "let x = sleep 100")
    # A program that dies in raw mode must not leave the terminal raw.
    sh.run("sh -c 'stty raw -echo; kill -9 $$'", "")
    interrupt(sh, "cat")


def at_prompt(sh):
    sh.type("echo no\x03")
    sh.wait("^C")
    sh.wait("chitin> ")
    sh.type("if (true) {\r")
    sh.wait("... ")
    sh.type("\x03")
    sh.wait("chitin> ")
    sh.run("echo yes", "yes\r\n")


def editing(sh):
    sh.run("echo ac\x1b[Db", "abc\r\n")
    sh.run("xecho çay\x01\x1b[3~", "çay\r\n")
    sh.run("\x1b[A", "çay\r\n")
    sh.run("\x1b[A\x1b[A", "abc\r\n")
    sh.run("echo " + "0123456789" * 12, "0123456789" * 12 + "\r\n")


def reads_input(sh):
    # Typed ahead: the first line is the command, the second is its input.
    sh.type("head -n 1 | wc -w\rtwo words\r")
    sh.wait("       2\r\n")
    sh.wait("chitin> ")


def history(sh):
    sh.run("echo kept", "kept\r\n")


def history_again(sh):
    sh.run("\x1b[A", "kept\r\n")
    mode = os.stat(f"{HOME.name}/.chitin_history").st_mode & 0o777
    assert mode == 0o600, oct(mode)


def nested(sh):
    sh.type("chitin-sh\r")
    sh.wait("chitin> ")
    interrupt(sh, "sleep 100")
    sh.type("\x04")
    sh.wait("chitin> ")
    interrupt(sh, "sleep 100")


def editor(sh):
    sh.type("edit note.txt\r")
    sh.wait("Ctrl-S save")
    sh.type("one\rtwo\rthree\x13")
    sh.wait("Saved")
    sh.type("\x06two\r\x0b!")  # find, cut the line, type
    sh.wait("(changed)")
    sh.type("\x11")
    sh.wait("Save the changes?")
    sh.type("y")
    sh.wait("\x1b[?1049l")
    sh.wait("chitin> ")
    with open(f"{HOME.name}/note.txt") as f:
        text = f.read()
    assert text == "one\n!three\n", repr(text)
    sh.type("edit note.txt\r")
    sh.wait("Ctrl-S save")
    sh.type("x\x11")
    sh.wait("Save the changes?")
    sh.type("n")
    sh.wait("chitin> ")
    sh.run("grep n *.txt", "one\r\n")


check("edit", editor)
check("Ctrl-C ends commands, not the shell", jobs)
check("Ctrl-C at the prompt", at_prompt)
check("line editing", editing)
check("typed-ahead input reaches the command", reads_input)
check("history", history)
check("history in a new shell", history_again)
check("nested shell", nested)
sys.exit(failed)
