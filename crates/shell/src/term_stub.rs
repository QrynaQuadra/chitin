//! Hosts without a Unix terminal (Windows): plain line input, no Ctrl-C handling.

use std::io;
use std::process::Command;

pub fn interrupted() -> bool {
    false
}

pub enum Input {
    Line(String),
    Cancel,
    Eof,
}

pub enum Terminal {}

impl Terminal {
    pub fn open() -> Option<Terminal> {
        None
    }

    pub fn prepare(&self, _: &mut Command, _: Option<u32>) {
        match *self {}
    }

    pub fn reclaim(&self) {
        match *self {}
    }

    pub fn read_line(&self, _: &str, _: &[String]) -> io::Result<Input> {
        match *self {}
    }
}
