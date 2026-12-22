//! Reads CSV exports from Rabobank (Netherlands) online banking, for current
//! and savings accounts. Columns are found by their header; amounts are signed,
//! so there is no separate debit/credit column as in ING's export.

use hedjr_plugin_sdk::{
    decode_text, has_extension, parse_date, parse_decimal, BankTransactionImporter, ImportError,
    Metadata, Options, Row,
};

pub struct RabobankCsv;

const ACCOUNT_HEADERS: [&str; 1] = ["iban/bban"];
const SEQUENCE_HEADERS: [&str; 1] = ["volgnr"];
const DATE_HEADERS: [&str; 1] = ["datum"];
const AMOUNT_HEADERS: [&str; 1] = ["bedrag"];
const PAYEE_HEADERS: [&str; 1] = ["naam tegenpartij"];
/// Rabobank splits a long description over up to three columns.
const MEMO_HEADERS: [&str; 3] = ["omschrijving-1", "omschrijving-2", "omschrijving-3"];

/// Rabobank writes dates as YYYY-MM-DD; accept DD-MM-YYYY too, as shown in the app.
const DATE_FORMATS: [&str; 2] = ["%Y-%m-%d", "%d-%m-%Y"];

fn invalid(message: String) -> ImportError {
    ImportError::InvalidFormat(message)
}

/// Rabobank's export uses `,`; accept `;` in case a spreadsheet re-saved it.
fn sniff_delimiter(header_line: &str) -> u8 {
    if header_line.matches(';').count() > header_line.matches(',').count() {
        b';'
    } else {
        b','
    }
}

fn normalise_header(cell: &str) -> String {
    cell.trim().trim_matches('"').trim().to_lowercase()
}

fn find_column(headers: &[String], names: &[&str]) -> Option<usize> {
    names
        .iter()
        .find_map(|name| headers.iter().position(|header| header == name))
}

struct Columns {
    account: Option<usize>,
    sequence: Option<usize>,
    date: usize,
    amount: usize,
    payee: Option<usize>,
    memo: Vec<usize>,
}

impl Columns {
    fn find(headers: &[String]) -> Result<Columns, ImportError> {
        let required = |names: &[&str], label: &str| {
            find_column(headers, names)
                .ok_or_else(|| invalid(format!("not a Rabobank export: no '{label}' column")))
        };
        Ok(Columns {
            account: find_column(headers, &ACCOUNT_HEADERS),
            sequence: find_column(headers, &SEQUENCE_HEADERS),
            date: required(&DATE_HEADERS, "Datum")?,
            amount: required(&AMOUNT_HEADERS, "Bedrag")?,
            payee: find_column(headers, &PAYEE_HEADERS),
            memo: MEMO_HEADERS
                .iter()
                .filter_map(|name| find_column(headers, &[name]))
                .collect(),
        })
    }
}

impl BankTransactionImporter for RabobankCsv {
    fn metadata() -> Metadata {
        Metadata {
            id: "rabobank-csv-nl".to_string(),
            name: "Rabobank (NL) CSV".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            description: env!("CARGO_PKG_DESCRIPTION").to_string(),
            author: "hedjr".to_string(),
            homepage: None,
            license: Some(env!("CARGO_PKG_LICENSE").to_string()),
        }
    }

    fn name() -> String {
        "Rabobank (NL) CSV".to_string()
    }

    fn file_extensions() -> Vec<String> {
        vec!["csv".to_string()]
    }

    /// IBAN/BBAN and Volgnr (sequence number) next to Datum and Bedrag are
    /// distinctive enough to claim the file outright.
    fn detect(filename: &str, head: &[u8]) -> u8 {
        if !has_extension(filename, &["csv"]) {
            return 0;
        }
        let text = decode_text(head);
        let first_line = text.lines().next().unwrap_or("");
        let delimiter = sniff_delimiter(first_line) as char;
        let headers: Vec<String> = first_line.split(delimiter).map(normalise_header).collect();
        match Columns::find(&headers) {
            Ok(columns) if columns.account.is_some() && columns.sequence.is_some() => 90,
            _ => 0,
        }
    }

    fn parse(data: &[u8], _options: &Options) -> Result<Vec<Row>, ImportError> {
        let text = decode_text(data);
        let delimiter = sniff_delimiter(text.lines().next().unwrap_or(""));
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .flexible(true)
            .trim(csv::Trim::All)
            .from_reader(text.as_bytes());

        let headers: Vec<String> = reader
            .headers()
            .map_err(|e| invalid(e.to_string()))?
            .iter()
            .map(normalise_header)
            .collect();
        let columns = Columns::find(&headers)?;

        let mut rows = Vec::new();
        for (index, record) in reader.records().enumerate() {
            let record = record.map_err(|e| invalid(e.to_string()))?;
            if record.iter().all(|field| field.is_empty()) {
                continue;
            }
            let line = record
                .position()
                .map(|p| p.line() as usize)
                .unwrap_or(index + 2);
            let cell = |col: usize| record.get(col).unwrap_or("");

            let date_raw = cell(columns.date);
            let date = parse_date(date_raw, &DATE_FORMATS).map_err(|_| {
                invalid(format!(
                    "line {line}: invalid date '{date_raw}', expected YYYY-MM-DD"
                ))
            })?;

            let amount = parse_decimal(cell(columns.amount), ',')
                .map_err(|e| invalid(format!("line {line}: {e}")))?;

            let memo = columns
                .memo
                .iter()
                .map(|&col| cell(col))
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");

            let external_id = match (columns.account.map(cell), columns.sequence.map(cell)) {
                (Some(account), Some(sequence)) if !account.is_empty() && !sequence.is_empty() => {
                    Some(format!("{account}:{sequence}"))
                }
                _ => None,
            };

            rows.push(Row {
                date,
                amount,
                payee: columns
                    .payee
                    .map(cell)
                    .filter(|payee| !payee.is_empty())
                    .map(str::to_string),
                memo: (!memo.is_empty()).then_some(memo),
                external_id,
            });
        }

        Ok(rows)
    }
}

hedjr_plugin_sdk::export_bank_transaction_importer!(RabobankCsv);

#[cfg(test)]
mod tests {
    use {
        super::*,
        hedjr_plugin_sdk::{chrono::NaiveDate, rust_decimal::Decimal},
        std::str::FromStr,
    };

    fn row(
        date: (i32, u32, u32),
        amount: &str,
        payee: Option<&str>,
        memo: Option<&str>,
        external_id: &str,
    ) -> Row {
        Row {
            date: NaiveDate::from_ymd_opt(date.0, date.1, date.2).unwrap(),
            amount: Decimal::from_str(amount).unwrap(),
            payee: payee.map(str::to_string),
            memo: memo.map(str::to_string),
            external_id: Some(external_id.to_string()),
        }
    }

    fn parse(data: &str) -> Result<Vec<Row>, ImportError> {
        RabobankCsv::parse(data.as_bytes(), &Options::default())
    }

    const HEADER: &str = "\"IBAN/BBAN\",\"Munt\",\"BIC\",\"Volgnr\",\"Datum\",\"Rentedatum\",\"Bedrag\",\"Saldo na trn\",\"Tegenrekening IBAN/BBAN\",\"Naam tegenpartij\",\"Naam uiteindelijke partij\",\"Naam initiërende partij\",\"BIC tegenpartij\",\"Code\",\"Batch ID\",\"Transactiereferentie\",\"Machtigingskenmerk\",\"Incassant ID\",\"Betalingskenmerk\",\"Omschrijving-1\",\"Omschrijving-2\",\"Omschrijving-3\",\"Reden retour\",\"Oorspr bedrag\",\"Oorspr munt\",\"Koers\"";

    /// A record with the given fields and the rest empty.
    fn record(sequence: &str, date: &str, amount: &str, payee: &str, memo: [&str; 3]) -> String {
        format!(
            "\"NL00RABO0123456789\",\"EUR\",\"RABONL2U\",\"{sequence}\",\"{date}\",\"{date}\",\"{amount}\",\"+1000,00\",\"\",\"{payee}\",\"\",\"\",\"\",\"bg\",\"\",\"\",\"\",\"\",\"\",\"{}\",\"{}\",\"{}\",\"\",\"\",\"\",\"\"",
            memo[0], memo[1], memo[2]
        )
    }

    #[test]
    fn reads_the_export() {
        let data = format!(
            "{HEADER}\n{}\n{}\n\n",
            record(
                "000000000000007001",
                "2026-06-13",
                "-54,32",
                "Albert Heijn 1234",
                ["Apple Pay", "", ""]
            ),
            record(
                "000000000000007002",
                "2026-06-25",
                "+3.250,00",
                "Werkgever BV",
                ["Salaris juni", "2026", ""]
            ),
        );

        assert_eq!(
            parse(&data).unwrap(),
            vec![
                row(
                    (2026, 6, 13),
                    "-54.32",
                    Some("Albert Heijn 1234"),
                    Some("Apple Pay"),
                    "NL00RABO0123456789:000000000000007001",
                ),
                row(
                    (2026, 6, 25),
                    "3250.00",
                    Some("Werkgever BV"),
                    Some("Salaris juni 2026"),
                    "NL00RABO0123456789:000000000000007002",
                ),
            ]
        );
    }

    #[test]
    fn leaves_an_empty_payee_and_memo_out() {
        let data = format!(
            "{HEADER}\n{}\n",
            record("1", "30-06-2026", "+3,21", "", ["", "", ""])
        );
        assert_eq!(
            parse(&data).unwrap(),
            vec![row(
                (2026, 6, 30),
                "3.21",
                None,
                None,
                "NL00RABO0123456789:1"
            )]
        );
    }

    #[test]
    fn reads_a_latin1_export() {
        let text = format!(
            "{HEADER}\n{}\n",
            record("1", "2026-06-01", "-1,00", "Café Zoë", ["", "", ""])
        );
        let latin1: Vec<u8> = text.chars().map(|c| c as u32 as u8).collect();
        let rows = RabobankCsv::parse(&latin1, &Options::default()).unwrap();
        assert_eq!(rows[0].payee.as_deref(), Some("Café Zoë"));
        assert_eq!(
            RabobankCsv::detect("export.csv", &latin1[..HEADER.len()]),
            90
        );
    }

    #[test]
    fn reports_the_line_of_a_bad_date() {
        let data = format!(
            "{HEADER}\n{}\n{}\n",
            record("1", "2026-06-01", "-1,00", "A", ["", "", ""]),
            record("2", "2026/06/02", "-1,00", "B", ["", "", ""]),
        );
        assert_eq!(
            parse(&data).unwrap_err().to_string(),
            "line 3: invalid date '2026/06/02', expected YYYY-MM-DD"
        );
    }

    #[test]
    fn reports_the_line_of_a_bad_amount() {
        let data = format!(
            "{HEADER}\n{}\n",
            record("1", "2026-06-01", "veel", "A", ["", "", ""])
        );
        assert_eq!(
            parse(&data).unwrap_err().to_string(),
            "line 2: invalid amount 'veel'"
        );
    }

    #[test]
    fn names_a_missing_column() {
        let error = parse("\"IBAN/BBAN\",\"Volgnr\",\"Datum\"\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "not a Rabobank export: no 'Bedrag' column"
        );
    }

    #[test]
    fn claims_only_rabobank_exports() {
        assert_eq!(
            RabobankCsv::detect("CSV_A_20260630.csv", HEADER.as_bytes()),
            90
        );
        assert_eq!(
            RabobankCsv::detect(
                "NL00INGB.csv",
                b"\"Datum\";\"Naam / Omschrijving\";\"Rekening\";\"Tegenrekening\";\"Code\";\"Af Bij\";\"Bedrag (EUR)\""
            ),
            0
        );
        assert_eq!(
            RabobankCsv::detect("export.csv", b"Date,Payee,Category,Memo,Outflow,Inflow\n"),
            0
        );
        assert_eq!(RabobankCsv::detect("bank.csv", b"Datum,Bedrag\n"), 0);
        assert_eq!(RabobankCsv::detect("CSV_A.txt", HEADER.as_bytes()), 0);
    }
}
