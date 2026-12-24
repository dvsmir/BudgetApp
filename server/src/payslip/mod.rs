//! Reading a payslip from its PDF. Nothing is saved here, and nothing leaves the service.
//!
//! 1. [`text`] turns the PDF into rows of text.
//! 2. A layout in [`LAYOUTS`] recognizes its rows and reads them, or gives a reason why it cannot.
//! 3. Each line gets a group if history or [`usual_group`] knows its description.
//!
//! The file has personal data, such as an address and a bank account number. Only what
//! [`PayslipRead`] has goes on, and nothing of the file may be logged.

mod fixed;
mod text;

use axum::extract::State;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use utoipa::ToSchema;

use crate::date::Day;
use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::money::{Amount, Currency};
use crate::pay::{self, PayGroup, RETROACTIVE};

const MAX_FILE: usize = 2 * 1024 * 1024;

/// What a layout reads. Each amount is in one line.
struct Payslip {
    employer: String,
    /// The employee number and the run, which only recognize the payslip.
    employee: String,
    run: String,
    period: String,
    /// The day on which the payslip was made.
    date: Day,
    currency: Currency,
    lines: Vec<SlipLine>,
}

struct SlipLine {
    description: String,
    /// As printed: a deduction is above zero when it lowers the net amount.
    amount: Amount,
    deduction: bool,
}

/// Reads rows, or returns none when they have another layout. The error says what is wrong.
type Layout = fn(&[String]) -> Option<Result<Payslip, String>>;
const LAYOUTS: [Layout; 1] = [fixed::read];

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PayslipFile {
    /// The PDF in Base64, at most 2 MB before that.
    content: String,
}

/// A payslip that was read, to check before it is saved as pay details.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayslipRead {
    /// The employer.
    payer: String,
    /// Such as "March 2026".
    period: String,
    /// The day on which the payslip was made.
    date: Day,
    currency: Currency,
    lines: Vec<ReadLine>,
    /// To save with the pay details, so that the payslip is recognized the next time.
    reference: String,
    /// The pay details, when this payslip was saved before.
    saved_id: Option<i64>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReadLine {
    description: String,
    amount: Amount,
    /// Whether it is among the deductions of the payslip, and otherwise among the payments.
    deduction: bool,
    /// Suggested from earlier payslips or a known description. None when the user has to choose.
    group: Option<PayGroup>,
}

/// Read a payslip without saving anything.
#[utoipa::path(
    post, path = "/payslips/read", tag = "income", request_body = PayslipFile,
    responses((status = 200, body = PayslipRead), (status = "default", body = ErrorBody))
)]
pub async fn read_payslip(
    State(db): State<Db>,
    Json(input): Json<PayslipFile>,
) -> ApiResult<axum::Json<PayslipRead>> {
    let refuse = |message: &str| ApiError::invalid("content", message);
    // Four characters for three bytes, so nothing larger has to be decoded.
    if input.content.len() / 4 * 3 > MAX_FILE + 2 {
        return Err(refuse("This file is larger than 2 MB."));
    }
    let file = BASE64_STANDARD
        .decode(input.content)
        .map_err(|_| refuse("The file did not arrive completely."))?;
    if file.len() > MAX_FILE {
        return Err(refuse("This file is larger than 2 MB."));
    }
    let rows = text::rows(file).await.map_err(refuse)?;
    let slip = LAYOUTS
        .iter()
        .find_map(|read| read(&rows))
        .ok_or_else(|| refuse("The layout of this payslip is not supported."))?
        .map_err(|message| refuse(&message))?;

    let mut tx = db.reader().begin().await?;
    let mut lines = vec![];
    for line in slip.lines {
        let known = learned_group(&mut tx, &slip.employer, &line).await?;
        lines.push(ReadLine {
            group: known.or_else(|| usual_group(&line)),
            description: line.description,
            amount: line.amount,
            deduction: line.deduction,
        });
    }
    let parts = [&slip.employer, &slip.employee, &slip.period, &slip.run];
    let reference = reference(&parts.map(|part| pay::key(part)));
    let saved_id = sqlx::query_scalar("SELECT id FROM pay_details WHERE reference = ?")
        .bind(&reference)
        .fetch_optional(&mut *tx)
        .await?;
    Ok(axum::Json(PayslipRead {
        payer: slip.employer,
        period: slip.period,
        date: slip.date,
        currency: slip.currency,
        lines,
        reference,
        saved_id,
    }))
}

/// The same for the same payslip. The parts cannot be read from it.
fn reference(parts: &[String]) -> String {
    let hash = Sha256::digest(parts.join("\n"));
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The group that the latest pay details of the employer have for the description, on the same
/// side.
async fn learned_group(
    conn: &mut SqliteConnection,
    employer: &str,
    line: &SlipLine,
) -> sqlx::Result<Option<PayGroup>> {
    let earlier: Vec<(String, PayGroup)> = sqlx::query_as(
        "SELECT l.description, l.grp FROM pay_details p JOIN pay_lines l ON l.pay_id = p.id
         WHERE p.payer_key = ? ORDER BY p.date DESC, p.id DESC, l.position",
    )
    .bind(pay::key(employer))
    .fetch_all(conn)
    .await?;
    let key = pay::kind_key(&line.description);
    let found = earlier.into_iter().find(|(description, group)| {
        group.is_earned() != line.deduction && pay::kind_key(description) == key
    });
    Ok(found.map(|(_, group)| group))
}

/// The group of descriptions that the supported layouts use. The corrections and the exempt
/// allowance are two halves of one tax rule that cancel each other out, so they stay together.
fn usual_group(line: &SlipLine) -> Option<PayGroup> {
    let key = pay::kind_key(&line.description);
    match (line.deduction, key.as_str()) {
        (
            false,
            "salary" | "holiday allowance" | "correction" | "correct. 30% spec." | "exempt all.",
        ) => Some(PayGroup::Pay),
        (false, "travel allowance" | "lunch allowance" | "insurance allow." | "canteen lunch") => {
            Some(PayGroup::Allowance)
        }
        (true, "wage tax" | "spec tax rate") => Some(PayGroup::Tax),
        (true, "canteen lunch") => Some(PayGroup::Other),
        _ => None,
    }
}
