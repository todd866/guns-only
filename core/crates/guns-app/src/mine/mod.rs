//! The mine: one-person pods in tunnels with no gravity, against each other and together. [`ship`] is a pod and its flight
//! computer, [`level`] the tunnels, [`rules`] the play, [`hands`] what each controller asks of a pod, and [`pilot`] a computer
//! that flies one. Every number of the game is in [`table`].

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::disallowed_methods)] // timing recorder only, never read by simulation
pub mod bench;
pub mod contract;
#[cfg(not(target_arch = "wasm32"))]
pub mod link;
pub mod hands;
pub mod level;
pub mod pilot;
pub mod rock;
pub mod rules;
pub mod ship;
pub mod site;
pub mod space;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod space_page;
pub mod space_path;
pub mod table;
