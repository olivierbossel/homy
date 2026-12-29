use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{NaiveDate, Utc};
use homy_core::{
    Result,
    subscriptions::{
        self, IgnoreSuggestion, NewSubscription, Subscription, SubscriptionQuery,
        SubscriptionSuggestion, SubscriptionSummary, UpdateSubscription,
    },
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_subscriptions, create_subscription))
        .routes(routes!(subscription_summary))
        .routes(routes!(subscription_suggestions))
        .routes(routes!(ignore_subscription_suggestion))
        .routes(routes!(
            get_subscription,
            update_subscription,
            delete_subscription
        ))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Today {
    /// The client's local date (defaults to today in UTC).
    today: Option<NaiveDate>,
}

impl Today {
    fn day(&self) -> NaiveDate {
        self.today.unwrap_or_else(|| Utc::now().date_naive())
    }
}

#[utoipa::path(get, path = "/subscriptions", tag = "subscriptions", params(SubscriptionQuery),
    responses((status = 200, body = Vec<Subscription>)))]
async fn list_subscriptions(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<SubscriptionQuery>,
) -> Result<Json<Vec<Subscription>>> {
    Ok(Json(subscriptions::list(&s.db, &a.viewer(), q).await?))
}

#[utoipa::path(post, path = "/subscriptions", tag = "subscriptions", params(Today),
    request_body = NewSubscription, responses((status = 201, body = Subscription)))]
async fn create_subscription(
    State(s): State<AppState>,
    a: Auth,
    Query(t): Query<Today>,
    Json(input): Json<NewSubscription>,
) -> Result<(StatusCode, Json<Subscription>)> {
    let sub = subscriptions::create(&s.db, &a.viewer(), input, t.day()).await?;
    Ok((StatusCode::CREATED, Json(sub)))
}

/// Monthly and yearly cost of active subscriptions, upcoming renewals and cancel-by deadlines.
#[utoipa::path(get, path = "/subscriptions/summary", tag = "subscriptions", params(Today),
    responses((status = 200, body = SubscriptionSummary)))]
async fn subscription_summary(
    State(s): State<AppState>,
    a: Auth,
    Query(t): Query<Today>,
) -> Result<Json<SubscriptionSummary>> {
    Ok(Json(
        subscriptions::summary(&s.db, &a.viewer(), t.day()).await?,
    ))
}

/// Recurring payees found in bills that aren't tracked as subscriptions yet.
#[utoipa::path(get, path = "/subscriptions/suggestions", tag = "subscriptions", params(Today),
    responses((status = 200, body = Vec<SubscriptionSuggestion>)))]
async fn subscription_suggestions(
    State(s): State<AppState>,
    a: Auth,
    Query(t): Query<Today>,
) -> Result<Json<Vec<SubscriptionSuggestion>>> {
    Ok(Json(
        subscriptions::suggestions(&s.db, &a.viewer(), t.day()).await?,
    ))
}

/// Don't suggest this payee to me again.
#[utoipa::path(post, path = "/subscriptions/suggestions/ignore", tag = "subscriptions",
    request_body = IgnoreSuggestion, responses((status = 204)))]
async fn ignore_subscription_suggestion(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<IgnoreSuggestion>,
) -> Result<StatusCode> {
    subscriptions::ignore(&s.db, a.household_id, a.user_id, input).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/subscriptions/{id}", tag = "subscriptions", params(Today),
    responses((status = 200, body = Subscription)))]
async fn get_subscription(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(t): Query<Today>,
) -> Result<Json<Subscription>> {
    Ok(Json(
        subscriptions::get(&s.db, &a.viewer(), id, t.day()).await?,
    ))
}

#[utoipa::path(patch, path = "/subscriptions/{id}", tag = "subscriptions", params(Today),
    request_body = UpdateSubscription, responses((status = 200, body = Subscription)))]
async fn update_subscription(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(t): Query<Today>,
    Json(input): Json<UpdateSubscription>,
) -> Result<Json<Subscription>> {
    Ok(Json(
        subscriptions::update(&s.db, &a.viewer(), id, input, t.day()).await?,
    ))
}

#[utoipa::path(delete, path = "/subscriptions/{id}", tag = "subscriptions",
    responses((status = 204)))]
async fn delete_subscription(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    subscriptions::delete(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}
