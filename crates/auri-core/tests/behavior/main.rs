//! What the state owner does, against the in-memory provider and with a virtual
//! clock. One program for all of it, so that a change to the core links once.
//! A folder for each part of Auri; what tests share is in `support`.

mod support;

mod add_ons;
mod web;
mod text;
mod review;
mod terminal;
mod office;
mod focus;
mod devices;
mod session;
