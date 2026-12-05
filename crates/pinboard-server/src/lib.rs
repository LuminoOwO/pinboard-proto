//! pinboard-server as a library: the server itself (`web`) and device tokens (`auth`).
//! The `pinboard-server` binary is a thin command line around it.

pub mod auth;
pub mod downloads;
pub mod oauth;
pub mod web;
