use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    accounts::{
        self, Account, AccountBalance, Category, CategoryRule, ImportResult, NewAccount,
        NewBalance, NewCategory, NewRule, NewTransaction, Transaction, TransactionPage,
        TransactionQuery, UpdateAccount, UpdateCategory, UpdateTransaction,
    },
    apps::money::bank,
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let import = OpenApiRouter::new()
        .routes(routes!(import_statement))
        // The handler enforces `HOMY_MAX_UPLOAD_MB` itself.
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .merge(import)
        .routes(routes!(list_accounts, create_account))
        .routes(routes!(get_account, update_account, delete_account))
        .routes(routes!(list_balances, add_balance))
        .routes(routes!(delete_balance))
        .routes(routes!(list_transactions, create_transaction))
        .routes(routes!(categorize_transactions))
        .routes(routes!(
            get_transaction,
            update_transaction,
            delete_transaction
        ))
        .routes(routes!(list_categories, create_category))
        .routes(routes!(update_category, delete_category))
        .routes(routes!(list_rules, create_rule))
        .routes(routes!(delete_rule))
}

// ---------------------------------------------------------------- accounts

#[utoipa::path(get, path = "/accounts", tag = "accounts",
    responses((status = 200, body = Vec<Account>)))]
async fn list_accounts(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Account>>> {
    Ok(Json(accounts::list_accounts(&s.db, &a.viewer()).await?))
}

#[utoipa::path(post, path = "/accounts", tag = "accounts", request_body = NewAccount,
    responses((status = 201, body = Account)))]
async fn create_account(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewAccount>,
) -> Result<(StatusCode, Json<Account>)> {
    let acc = accounts::create_account(&s.db, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(acc)))
}

#[utoipa::path(get, path = "/accounts/{id}", tag = "accounts",
    responses((status = 200, body = Account)))]
async fn get_account(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Account>> {
    Ok(Json(accounts::get_account(&s.db, &a.viewer(), id).await?))
}

#[utoipa::path(patch, path = "/accounts/{id}", tag = "accounts", request_body = UpdateAccount,
    responses((status = 200, body = Account)))]
async fn update_account(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateAccount>,
) -> Result<Json<Account>> {
    Ok(Json(
        accounts::update_account(&s.db, &a.viewer(), id, input).await?,
    ))
}

/// Delete an account and all its transactions.
#[utoipa::path(delete, path = "/accounts/{id}", tag = "accounts", responses((status = 204)))]
async fn delete_account(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    accounts::delete_account(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The balances of an account, latest first: the latest is the account's balance.
#[utoipa::path(get, path = "/accounts/{id}/balances", tag = "accounts",
    responses((status = 200, body = Vec<AccountBalance>)))]
async fn list_balances(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<AccountBalance>>> {
    Ok(Json(accounts::list_balances(&s.db, &a.viewer(), id).await?))
}

/// Enter the balance of an account on a day (for accounts without statements).
#[utoipa::path(post, path = "/accounts/{id}/balances", tag = "accounts", request_body = NewBalance,
    responses((status = 201, body = AccountBalance)))]
async fn add_balance(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<NewBalance>,
) -> Result<(StatusCode, Json<AccountBalance>)> {
    let b = accounts::add_balance(&s.db, &a.viewer(), id, input).await?;
    Ok((StatusCode::CREATED, Json(b)))
}

#[utoipa::path(delete, path = "/accounts/{id}/balances/{balance_id}", tag = "accounts",
    responses((status = 204)))]
async fn delete_balance(
    State(s): State<AppState>,
    a: Auth,
    Path((id, balance_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    accounts::delete_balance(&s.db, &a.viewer(), id, balance_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(ToSchema)]
#[allow(dead_code)]
struct StatementForm {
    /// A camt.053/052/054 XML, OFX, CSV or PDF statement.
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Import a bank statement (camt, OFX, CSV or PDF; detected automatically). Its closing
/// balance, when stated, becomes the account's balance. A PDF is kept as a statement document.
#[utoipa::path(post, path = "/accounts/{id}/import", tag = "accounts",
    request_body(content = StatementForm, content_type = "multipart/form-data"),
    responses((status = 200, body = ImportResult)))]
async fn import_statement(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    form: Multipart,
) -> Result<Json<ImportResult>> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    if up.bytes.starts_with(b"%PDF") || up.filename.to_lowercase().ends_with(".pdf") {
        let account = accounts::get_account(&s.db, &a.viewer(), id).await?;
        let (_, r) = bank::import_pdf(
            &s.db,
            &s.storage,
            &s.config.ai,
            // Scans need local text recognition, which takes too long for a request.
            None,
            &a,
            Some(account),
            &up.filename,
            up.bytes,
            chrono::Utc::now().date_naive(),
            None,
        )
        .await?;
        return Ok(Json(r));
    }
    Ok(Json(
        accounts::import(&s.db, &a.viewer(), id, &up.bytes, Default::default()).await?,
    ))
}

// ---------------------------------------------------------------- transactions

#[utoipa::path(get, path = "/transactions", tag = "accounts", params(TransactionQuery),
    responses((status = 200, body = TransactionPage)))]
async fn list_transactions(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<TransactionQuery>,
) -> Result<Json<TransactionPage>> {
    Ok(Json(
        accounts::list_transactions(&s.db, &a.viewer(), q).await?,
    ))
}

#[utoipa::path(post, path = "/transactions", tag = "accounts", request_body = NewTransaction,
    responses((status = 201, body = Transaction)))]
async fn create_transaction(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewTransaction>,
) -> Result<(StatusCode, Json<Transaction>)> {
    let t = accounts::create_transaction(&s.db, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(t)))
}

/// Queue AI categorisation of uncategorised transactions.
#[utoipa::path(post, path = "/transactions/categorize", tag = "accounts",
    responses((status = 202)))]
async fn categorize_transactions(State(s): State<AppState>, a: Auth) -> Result<StatusCode> {
    accounts::queue_categorize(&s.db, a.household_id).await?;
    Ok(StatusCode::ACCEPTED)
}

#[utoipa::path(get, path = "/transactions/{id}", tag = "accounts",
    responses((status = 200, body = Transaction)))]
async fn get_transaction(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Transaction>> {
    Ok(Json(
        accounts::get_transaction(&s.db, &a.viewer(), id).await?,
    ))
}

#[utoipa::path(patch, path = "/transactions/{id}", tag = "accounts",
    request_body = UpdateTransaction, responses((status = 200, body = Transaction)))]
async fn update_transaction(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateTransaction>,
) -> Result<Json<Transaction>> {
    Ok(Json(
        accounts::update_transaction(&s.db, &a.viewer(), id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/transactions/{id}", tag = "accounts", responses((status = 204)))]
async fn delete_transaction(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    accounts::delete_transaction(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- categories & rules

#[utoipa::path(get, path = "/categories", tag = "accounts",
    responses((status = 200, body = Vec<Category>)))]
async fn list_categories(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Category>>> {
    Ok(Json(
        accounts::list_categories(&s.db, a.household_id).await?,
    ))
}

#[utoipa::path(post, path = "/categories", tag = "accounts", request_body = NewCategory,
    responses((status = 201, body = Category)))]
async fn create_category(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewCategory>,
) -> Result<(StatusCode, Json<Category>)> {
    let c = accounts::create_category(&s.db, a.household_id, input).await?;
    Ok((StatusCode::CREATED, Json(c)))
}

#[utoipa::path(patch, path = "/categories/{id}", tag = "accounts", request_body = UpdateCategory,
    responses((status = 200, body = Category)))]
async fn update_category(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateCategory>,
) -> Result<Json<Category>> {
    Ok(Json(
        accounts::update_category(&s.db, a.household_id, id, input).await?,
    ))
}

/// Delete a category; its transactions become uncategorised and its rules are removed.
#[utoipa::path(delete, path = "/categories/{id}", tag = "accounts", responses((status = 204)))]
async fn delete_category(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    accounts::delete_category(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/category-rules", tag = "accounts",
    responses((status = 200, body = Vec<CategoryRule>)))]
async fn list_rules(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<CategoryRule>>> {
    Ok(Json(accounts::list_rules(&s.db, a.household_id).await?))
}

#[derive(Serialize, ToSchema)]
struct RuleCreated {
    rule: CategoryRule,
    /// Uncategorised transactions the rule categorised right away.
    applied: u64,
}

#[utoipa::path(post, path = "/category-rules", tag = "accounts", request_body = NewRule,
    responses((status = 201, body = RuleCreated)))]
async fn create_rule(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewRule>,
) -> Result<(StatusCode, Json<RuleCreated>)> {
    let (rule, applied) = accounts::upsert_rule(&s.db, a.household_id, input).await?;
    Ok((StatusCode::CREATED, Json(RuleCreated { rule, applied })))
}

#[utoipa::path(delete, path = "/category-rules/{id}", tag = "accounts", responses((status = 204)))]
async fn delete_rule(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    accounts::delete_rule(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
