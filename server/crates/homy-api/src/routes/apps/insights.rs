//! Money insights: forecast, alerts, the month review and the member's Money settings.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use chrono::NaiveDate;
use homy_core::{
    Error, Result,
    apps::money::insights::{self, Alert, Forecast, MoneySettings, MonthReview},
    spaces::Space,
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(money_forecast))
        .routes(routes!(money_alerts))
        .routes(routes!(dismiss_money_alert))
        .routes(routes!(money_review))
        .routes(routes!(money_settings, set_money_settings))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Today {
    /// The client's local date (defaults to today in UTC).
    pub today: Option<NaiveDate>,
    /// Only this space (`mine`, `family` or a space id); the spaces the member selected when
    /// absent.
    pub space: Option<Space>,
}

fn today(q: &Today) -> NaiveDate {
    q.today.unwrap_or_else(|| chrono::Utc::now().date_naive())
}

/// Where each account the member sees is heading: its balance, open bills, renewals and the
/// payments that come back every month, until the end of the month.
#[utoipa::path(get, path = "/money/forecast", tag = "money", params(Today),
    responses((status = 200, body = Forecast)))]
async fn money_forecast(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<Today>,
) -> Result<Json<Forecast>> {
    let v = a.viewer_in(&s.db, q.space).await?;
    Ok(Json(insights::forecast(&s.db, &v, today(&q)).await?))
}

/// What stands out in the member's money, newest first, without the ones they dismissed.
#[utoipa::path(get, path = "/money/alerts", tag = "money", params(Today),
    responses((status = 200, body = Vec<Alert>)))]
async fn money_alerts(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<Today>,
) -> Result<Json<Vec<Alert>>> {
    let settings = insights::settings(&s.db, a.household_id, a.user_id).await?;
    let v = a.viewer_in(&s.db, q.space).await?;
    Ok(Json(
        insights::alerts(&s.db, &v, today(&q), &settings).await?,
    ))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DismissAlert {
    pub key: String,
}

/// Hide an alert for me.
#[utoipa::path(post, path = "/money/alerts/dismiss", tag = "money", request_body = DismissAlert,
    responses((status = 204)))]
async fn dismiss_money_alert(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<DismissAlert>,
) -> Result<StatusCode> {
    insights::dismiss(&s.db, a.household_id, a.user_id, &input.key).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReviewQuery {
    /// `YYYY-MM`; defaults to last month.
    pub month: Option<String>,
    /// Whose month: `mine`, `family` or a space id; the spaces the member selected, added up,
    /// when absent.
    pub space: Option<Space>,
}

/// A month in review: spending against the plan and the month before, where it went, the
/// largest payments.
#[utoipa::path(get, path = "/money/review", tag = "money", params(ReviewQuery),
    responses((status = 200, body = MonthReview)))]
async fn money_review(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<ReviewQuery>,
) -> Result<Json<MonthReview>> {
    let month = match q.month.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
        Some(m) => NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d")
            .map_err(|_| Error::validation("month must be YYYY-MM"))?,
        None => {
            let t = chrono::Utc::now().date_naive();
            chrono::Datelike::with_day0(&t, 0).unwrap_or(t) - chrono::Months::new(1)
        }
    };
    let spaces = a.view_spaces(&s.db, q.space).await?;
    Ok(Json(
        insights::review(&s.db, &a.viewer(), &spaces, month).await?,
    ))
}

/// My Money settings: alerts and what goes to my chats.
#[utoipa::path(get, path = "/money/settings", tag = "money",
    responses((status = 200, body = MoneySettings)))]
async fn money_settings(State(s): State<AppState>, a: Auth) -> Result<Json<MoneySettings>> {
    Ok(Json(
        insights::settings(&s.db, a.household_id, a.user_id).await?,
    ))
}

#[utoipa::path(put, path = "/money/settings", tag = "money", request_body = MoneySettings,
    responses((status = 200, body = MoneySettings)))]
async fn set_money_settings(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<MoneySettings>,
) -> Result<Json<MoneySettings>> {
    Ok(Json(
        insights::set_settings(&s.db, a.household_id, a.user_id, input).await?,
    ))
}

/// Send Money alerts and month reviews to the members' chats, every 15 minutes.
pub fn schedule(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(900));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            homy_logs::new_trace(&state.logs, async {
                match insights::run_notices(&state.db, &state.config.channels, chrono::Utc::now())
                    .await
                {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(sent = n, "money notices sent"),
                    Err(e) => tracing::warn!("money notices: {e}"),
                }
            })
            .await;
        }
    })
}
