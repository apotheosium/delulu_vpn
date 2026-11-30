//! Core of the privileged daemon, exposed as a library so the D-Bus surface,
//! firewall rules and supervisor can be unit tested without root.

pub mod dbus;
pub mod firewall;
pub mod paths;
pub mod polkit;
pub mod supervisor;
