//! Shared child-process helpers for the workspace's non-interactive spawns.
//!
//! A GUI-subsystem process on Windows hands every child a fresh console
//! window unless the child is created with `CREATE_NO_WINDOW`. The desktop
//! ships as a GUI binary, so git probes, cargo checks, and verification
//! commands spawned from library code route through [`quiet_command`] and
//! never flash a console. Captured stdout/stderr piping is unaffected on
//! every platform; on non-Windows platforms this is a no-op.

use std::process::Command;

/// Prepare `command` for a non-interactive spawn whose output is captured
/// through pipes: on Windows, suppress the console window a GUI parent
/// would otherwise allocate for it. Never use this for a spawn whose
/// purpose is a visible terminal or editor — those keep their window.
pub fn quiet_command(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW (0x0800_0000): run without a console window.
        command.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_command_leaves_the_command_usable() {
        // The helper must never consume or break the command it prepares:
        // the same value still spawns and reports its program afterwards.
        let mut command = Command::new("git");
        quiet_command(&mut command);
        assert_eq!(command.get_program(), "git");
    }
}
