//! Kova Database: jendela terpisah untuk MySQL/MariaDB, PostgreSQL, SQLite
//! (Redis dan MongoDB baru Test/Connect; browse menyusul di BD). Kontrak UI
//! ada di `types.rs` dan `src/database/api.ts`.

pub mod catalog;
pub mod commands;
mod env_link;
pub mod errors;
pub mod export;
mod xlsx;
pub mod import;
pub mod lock;
pub mod secret;
pub mod session;
pub mod sql;
mod search_filter;
pub mod find_data;
pub mod store;
pub mod tunnel;
pub mod types;
pub mod window;

#[cfg(test)]
mod sqlite_tests;

pub mod query_script;
pub mod query;
mod query_history;
mod query_explain;
mod query_preview;
mod query_file;

mod schema_catalog;
mod schema;
mod migration;

mod schema_diff;
mod data_move;
mod tabular;
mod db_dump;

pub mod mssql;
mod mongo_browser;
mod redis_browser;
mod redis_databases;

#[cfg(test)]
mod nosql_tests;

mod project;
