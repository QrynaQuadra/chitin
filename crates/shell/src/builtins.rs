pub const HELP: &str = "\
Built-in commands:
  help            Show this message
  echo [text…]    Print arguments
  clear           Clear the screen
  cd [dir]        Change working directory
  pwd             Print working directory
  focus <n|dir>   Enter a directory from the listing; 'back' returns
  exit [code]     Leave the shell
  env [NAME=value]  Show or set what programs get; env -u NAME removes

Object shell:
  ls | filter size > 1024 | show
  filter <expr>   Keep matching objects, e.g. size > 10KB and name != \"x\"
  show            Print name, size and path
  open <n|path>   Print paths from the last listing: open 2, open 2-4, open 2,5
  ps | filter name == \"x\" | kill   Stop processes
  edit notes.txt  Change a text file; df shows free disk space
  service list | filter state == \"failed\" | service restart
  pick <n…>       Select objects for later verbs; also: pick where <expr>

Scripts (.chi): let x = ls /bin | filter size > 1MB
  if (cond) { } else { }   while (cond) { }   for x in list { }
  fn twice(n) { return n * 2 }   echo ${twice(4)}
  import fs       Load a kit, then: fs.files(\"/bin\") | show

Keys: arrows, Home/End, Ctrl-A/E/U/K/W/L; Up/Down history; Ctrl-C stops a command.

Files: *.txt and a?.log match names; quote them to keep the text.
Redirection: < file, > file, >> file, 2> file, 2>&1. Programs come from PATH (/bin).
";

pub const CLEAR: &str = "\x1b[2J\x1b[H";
