//! Reads a whole sample statement and compares it with what hedjr imported
//! from it when this plugin was a core plugin.

use {
    hedjr_plugin_sdk::{BankTransactionImporter, Options},
    hedjr_plugin_rabobank_csv_nl::RabobankCsv,
};

const STATEMENT: &[u8] = include_bytes!("fixtures/rabobank-nl.csv");
const EXPECTED: &str = include_str!("fixtures/rabobank-nl.csv.expected.json");

#[test]
fn is_detected() {
    assert_eq!(RabobankCsv::detect("rabobank-nl.csv", STATEMENT), 90);
}

#[test]
fn reads_the_sample_statement() {
    let actual: Vec<serde_json::Value> = RabobankCsv::parse(STATEMENT, &Options::default())
        .unwrap()
        .into_iter()
        .map(|row| {
            serde_json::json!({
                "date": row.date.format("%Y-%m-%d").to_string(),
                "total": row.amount.to_string(),
                "payee_name": row.payee,
                "memo": row.memo,
            })
        })
        .collect();
    let expected: Vec<serde_json::Value> = serde_json::from_str(EXPECTED).unwrap();
    assert_eq!(actual, expected);
}
