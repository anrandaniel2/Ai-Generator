//! Everything about a film that doesn't need the 3D engine: the project
//! model, the animation library, the sets, the timeline compiler that turns a
//! project into a Roblox place, and the NIM agent that writes projects.

pub mod agent;
pub mod clip;
pub mod compile;
pub mod library;
pub mod live;
pub mod mcp;
pub mod model;
pub mod net;
pub mod path;
pub mod place;
pub mod roblox;
pub mod sets;
pub mod sfx;
pub mod tools;
pub mod validate;
pub mod view;
