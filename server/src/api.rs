//! The API under `/api/v1` and its OpenAPI description.

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::any;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::db::Db;
use crate::error::{ApiError, ErrorBody};
use crate::{
    accounts, auth, budget, categories, category_groups, configuration, dashboard, deductions,
    entries, import, pay, payslip, plans, summary, tags, transactions, transfers, trends,
};

const ROOT: &str = "/api/v1";

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Household budget",
        description = "Amounts are decimal text, such as \"1234.56\"."
    ),
    components(schemas(ErrorBody, crate::entries::FilterType))
)]
struct Description;

/// Paths that work without a session.
fn open() -> OpenApiRouter<Db> {
    OpenApiRouter::new().routes(routes!(auth::login))
}

/// Paths that need a session.
fn protected() -> OpenApiRouter<Db> {
    OpenApiRouter::new()
        .routes(routes!(auth::me))
        .routes(routes!(auth::logout))
        .routes(routes!(accounts::list_accounts, accounts::add_account))
        .routes(routes!(accounts::change_account, accounts::delete_account))
        .routes(routes!(
            accounts::list_value_updates,
            accounts::add_value_update
        ))
        .routes(routes!(accounts::list_repayments))
        .routes(routes!(
            accounts::change_value_update,
            accounts::delete_value_update
        ))
        .routes(routes!(
            categories::list_categories,
            categories::add_category
        ))
        .routes(routes!(
            categories::change_category,
            categories::delete_category
        ))
        .routes(routes!(
            category_groups::list_groups,
            category_groups::add_group
        ))
        .routes(routes!(
            category_groups::change_group,
            category_groups::delete_group
        ))
        .routes(routes!(
            configuration::save_configuration,
            configuration::load_configuration
        ))
        .routes(routes!(tags::list_tags, tags::add_tag))
        .routes(routes!(tags::change_tag, tags::delete_tag))
        .routes(routes!(
            entries::list_entries,
            transactions::add_transaction
        ))
        .routes(routes!(
            entries::get_entry,
            transactions::change_transaction,
            transactions::delete_transaction
        ))
        .routes(routes!(transfers::add_transfer))
        .routes(routes!(
            transfers::get_transfer,
            transfers::change_transfer,
            transfers::delete_transfer
        ))
        .routes(routes!(summary::get_summary))
        .routes(routes!(budget::get_budget))
        .routes(routes!(budget::set_first_month))
        .routes(routes!(budget::set_assignment))
        .routes(routes!(budget::move_money))
        .routes(routes!(budget::copy_previous_month))
        .routes(routes!(plans::set_planned_income))
        .routes(routes!(plans::set_planned_savings))
        .routes(routes!(dashboard::get_dashboard))
        .routes(routes!(deductions::get_deductions))
        .routes(routes!(trends::get_trends))
        .routes(routes!(pay::add_pay_details))
        .routes(routes!(pay::list_candidates))
        .routes(routes!(pay::list_payers))
        .routes(routes!(
            pay::get_pay_details,
            pay::change_pay_details,
            pay::delete_pay_details
        ))
        .routes(routes!(import::list_imports))
        .routes(routes!(import::delete_import))
        .merge(files())
}

/// Requests that carry a whole file.
fn files() -> OpenApiRouter<Db> {
    OpenApiRouter::new()
        .routes(routes!(import::check_file))
        .routes(routes!(import::add_import))
        .routes(routes!(payslip::read_payslip))
        .layer(DefaultBodyLimit::max(import::MAX_BODY))
}

pub fn router(db: Db) -> Router {
    let session = middleware::from_fn_with_state(db.clone(), auth::require_session);
    let api = open().merge(protected().route_layer(session));
    let (router, _) = OpenApiRouter::new().nest(ROOT, api).split_for_parts();
    router
        .route("/api", any(not_found))
        .route("/api/{*path}", any(not_found))
        .method_not_allowed_fallback(async || ApiError::MethodNotAllowed)
        .with_state(db)
}

async fn not_found() -> ApiError {
    ApiError::NotFound
}

pub fn openapi() -> utoipa::openapi::OpenApi {
    OpenApiRouter::with_openapi(Description::openapi())
        .nest(ROOT, open().merge(protected()))
        .into_openapi()
}

/// The description as committed in `api/openapi.json`.
pub fn openapi_file() -> String {
    openapi()
        .to_pretty_json()
        .expect("the description is valid JSON")
        + "\n"
}
