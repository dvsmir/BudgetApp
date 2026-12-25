//! Household budget service: one process that serves the API and the web app.

pub mod accounts;
pub mod api;
pub mod auth;
pub mod backup;
pub mod bank_number;
pub mod budget;
pub mod by_year;
pub mod categories;
pub mod category_groups;
pub mod config;
pub mod configuration;
pub mod dashboard;
pub mod date;
pub mod db;
pub mod deductions;
pub mod entries;
pub mod error;
pub mod extract;
pub mod import;

pub mod interest;
pub mod keywords;
pub mod ledger;
pub mod money;
pub mod pay;
pub mod payslip;
pub mod plans;
pub mod ruling;
pub mod summary;
pub mod tags;
pub mod text;
pub mod tls;
pub mod transactions;
pub mod transfers;
pub mod trends;
pub mod wealth;
pub mod web;

#[cfg(test)]
mod constraints;
