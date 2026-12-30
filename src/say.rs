//! `print!` and its relatives for a reader who may stop early, such as `head`. Those of the standard
//! library panic then, in the middle of the work.
use std::{fmt::Arguments, io::ErrorKind, io::Write};

/// Writes as far as anyone reads. The work goes on, because it can be more than its text.
pub fn say(mut to: impl Write, text: Arguments) {
    if let Err(e) = to.write_fmt(text)
        && e.kind() != ErrorKind::BrokenPipe
    {
        panic!("cannot write the answer: {e}");
    }
}

#[macro_export]
macro_rules! print {
    ($($text:tt)*) => { $crate::say::say(::std::io::stdout(), format_args!($($text)*)) };
}

#[macro_export]
macro_rules! println {
    ($($text:tt)*) => { $crate::say::say(::std::io::stdout(), format_args!("{}\n", format_args!($($text)*))) };
}

#[macro_export]
macro_rules! eprint {
    ($($text:tt)*) => { $crate::say::say(::std::io::stderr(), format_args!($($text)*)) };
}

#[macro_export]
macro_rules! eprintln {
    ($($text:tt)*) => { $crate::say::say(::std::io::stderr(), format_args!("{}\n", format_args!($($text)*))) };
}
