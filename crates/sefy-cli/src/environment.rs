//! Secrets handed over in environment variables, and how far they go.
//!
//! A script passes the master password in a variable and names it with
//! `--password-env`. Left where it is, the variable is inherited by everything
//! sefy starts: the editor, the transport and the `git` or `ssh` under it, the
//! browser. A transport is promised sealed bytes and nothing else, and the
//! password in its environment is what opens them. So before anything else is
//! done the named variables are read and taken out, and whatever is started
//! afterwards finds an environment that never had them.

use anyhow::{Context, Result};
use clap::ArgMatches;
use clap::parser::ValueSource;
use std::collections::{BTreeSet, HashMap};
use std::env::VarError;
use std::sync::OnceLock;
use zeroize::Zeroizing;

/// What the named variables held, by the name each was asked for under.
static TAKEN: OnceLock<HashMap<String, Result<Zeroizing<String>, VarError>>> = OnceLock::new();

/// Reads every variable the command line names as holding a secret, and takes
/// it out of this process's environment.
///
/// # Safety
///
/// Changes the environment, so nothing else may be running yet: this is called
/// at the top of `main`, before any thread is started.
pub unsafe fn take(matches: &ArgMatches) {
    let names = named(matches);
    // All read before any is removed: two options may name one variable.
    let taken: HashMap<_, _> =
        names.into_iter().map(|name| (name.clone(), std::env::var(&name).map(Zeroizing::new))).collect();
    for name in taken.keys().filter(|name| is_a_name(name)) {
        unsafe {
            overwrite(name);
            std::env::remove_var(name);
        }
    }
    let _ = TAKEN.set(taken);
}

/// The secret that was in `variable` when sefy started.
pub fn secret(variable: &str) -> Result<Zeroizing<String>> {
    TAKEN
        .get()
        .and_then(|taken| taken.get(variable))
        .cloned()
        .unwrap_or(Err(VarError::NotPresent))
        .with_context(|| format!("cannot read the password from ${variable}"))
}

/// The variables named on the command line: the value of every option called
/// `--…-env`, and what stands after the `=` where it pairs a field with one.
///
/// Told by the option's name rather than listed, so that an option added later
/// is not one that was forgotten here.
fn named(matches: &ArgMatches) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for id in matches.ids().filter(|id| id.as_str().ends_with("_env")) {
        if matches.value_source(id.as_str()) != Some(ValueSource::CommandLine) {
            continue;
        }
        for value in matches.get_raw(id.as_str()).into_iter().flatten().filter_map(|value| value.to_str()) {
            names.insert(value.split_once('=').map_or(value, |(_, variable)| variable).to_owned());
        }
    }
    if let Some((_, inner)) = matches.subcommand() {
        names.extend(named(inner));
    }
    names
}

/// Whether the system could have a variable of this name at all; removing one
/// it could not is a panic rather than an error.
fn is_a_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['=', '\0'])
}

/// Writes over the value where the system keeps it.
///
/// On Unix a process begins with its environment on the stack, and taking a
/// variable out only forgets where it was: the bytes stay, and are what
/// `/proc/<pid>/environ` and `ps e` show for as long as the process lives.
///
/// # Safety
///
/// As [`take`]; and nothing may be holding on to the value.
#[cfg(unix)]
unsafe fn overwrite(name: &str) {
    unsafe extern "C" {
        fn getenv(name: *const std::ffi::c_char) -> *mut std::ffi::c_char;
    }
    let Ok(name) = std::ffi::CString::new(name) else {
        return;
    };
    unsafe {
        let value = getenv(name.as_ptr());
        if !value.is_null() {
            let length = std::ffi::CStr::from_ptr(value).count_bytes();
            zeroize::zeroize_bytes(std::slice::from_raw_parts_mut(value.cast::<u8>(), length));
        }
    }
}

/// Windows keeps the environment in a block of its own and closes it up when a
/// variable is taken out.
#[cfg(not(unix))]
unsafe fn overwrite(_: &str) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use clap::{Arg, Command, CommandFactory};

    fn names(line: &str) -> Vec<String> {
        named(&Cli::command().get_matches_from(line.split(' '))).into_iter().collect()
    }

    #[test]
    fn every_variable_named_on_the_line_is_found() {
        assert_eq!(names("sefy ls"), [""; 0]);
        assert_eq!(names("sefy --password-env A ls"), ["A"]);
        assert_eq!(names("sefy ls --password-env A"), ["A"]);
        assert_eq!(names("sefy --password-env A change-password --new-password-env B"), ["A", "B"]);
        assert_eq!(names("sefy edit bank --secret-env pin=C --secret-env iban=D"), ["C", "D"]);
        assert_eq!(names("sefy add login x --login ada --item-password-env E"), ["E"]);
    }

    /// An option that takes the name of a variable and is called anything else
    /// would leave that variable where it is.
    #[test]
    fn an_option_that_names_a_variable_says_so_in_its_name() {
        fn look(command: &Command, seen: &mut usize) {
            for arg in command.get_arguments() {
                let asks = arg.get_value_names().unwrap_or_default().iter().any(|name| name.ends_with("VAR"));
                // `sefy run --env` names the variables it fills.
                if asks && !(command.get_name() == "run" && arg.get_id() == "env") {
                    assert!(arg.get_id().as_str().ends_with("_env"), "{} {}", command.get_name(), described(arg));
                    *seen += 1;
                }
            }
            command.get_subcommands().for_each(|inner| look(inner, seen));
        }
        fn described(arg: &Arg) -> String {
            format!("--{}", arg.get_long().unwrap_or_default())
        }
        let mut seen = 0;
        look(&Cli::command(), &mut seen);
        assert!(seen > 8, "only {seen} such options were looked at");
    }

    #[test]
    fn a_name_no_variable_can_have_is_left_alone() {
        for name in ["", "A=B", "A\0"] {
            assert!(!is_a_name(name), "{name:?}");
        }
        assert!(is_a_name("SEFY_PASSWORD"));
    }
}
