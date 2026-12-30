//! Routes of the household apps. Each app's routes carry its [`AppId`], so the [`Auth`] extractor
//! answers 404 when the household has turned that app off.
//!
//! [`Auth`]: crate::extract::Auth

pub mod accounts;
pub mod budget;
pub mod calendar;
pub mod chores;
pub mod contacts;
pub mod devices;
pub mod documents;
pub mod insights;
pub mod invoices;
pub mod merchants;
pub mod photo_insights;
pub mod photos;
pub mod planning;
pub mod rewards;
pub mod shopping;
pub mod subscriptions;
pub mod todo;

use crate::state::AppState;
use homy_core::apps::AppId;
use tower_http::add_extension::AddExtensionLayer;
use utoipa_axum::router::OpenApiRouter;

fn app(id: AppId, router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    router.layer(AddExtensionLayer::new(id))
}

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .merge(app(AppId::Money, invoices::router()))
        .merge(app(AppId::Money, subscriptions::router()))
        .merge(app(AppId::Money, budget::router()))
        .merge(app(AppId::Money, accounts::router()))
        .merge(app(AppId::Money, merchants::router()))
        .merge(app(AppId::Money, insights::router()))
        .merge(app(AppId::Money, planning::router()))
        .merge(app(AppId::Documents, documents::router()))
        .merge(app(AppId::Calendar, calendar::router()))
        .merge(app(AppId::Contacts, contacts::router()))
        .merge(app(AppId::Shopping, shopping::router()))
        .merge(app(AppId::Photos, photos::router()))
        .merge(app(AppId::Photos, devices::router()))
        .merge(app(AppId::Chores, chores::router()))
        .merge(app(AppId::Todo, todo::router()))
        .merge(app(AppId::Rewards, rewards::router()))
}
