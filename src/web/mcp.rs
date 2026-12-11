//! MCP endpoint: everything a person can do in the app, as tools for an AI
//! assistant. Callers authenticate with a personal API token (Settings → AI
//! assistants) and act in the token's active household with their own role,
//! through the same `core` services as the web handlers.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use chrono::{NaiveDate, TimeDelta, Weekday};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, ServerHandler, schemars, tool, tool_handler, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::AppState;
use crate::core::auth::{self, Identity};
use crate::core::catalog::{Agg, Catalog, Filter, Food, Line};
use crate::core::foods::{self, FoodInput, LineInput};
use crate::core::grocery::{self, ItemEdit, Target};
use crate::core::planner::{self, ExtraInput, Meal, MealInput, Repeat, Scope};
use crate::core::{Error, Result, households, parse_date, prep, recipe_import, transfer};
use crate::units;

/// Most foods returned by one search.
const SEARCH_LIMIT: usize = 200;

const INSTRUCTIONS: &str = "Meals is a household meal planner. Tools act in the caller's active household \
(see whoami; change it with switch_household). Members can read everything and tick grocery items; \
only the household owner can change plans, foods, lists, prep sessions and the household. \
Foods are recipes (with ingredient lines) or plain ingredients; meals and prep refer to foods by name. \
Dates are YYYY-MM-DD and times HH:MM in the household's timezone.";

/// The `/mcp` service. Stateless: each POST carries its own bearer token.
pub fn service(app: AppState) -> StreamableHttpService<Mcp, NeverSessionManager> {
    // The bearer token, not the Host header, protects this endpoint, so the
    // DNS-rebinding host allowlist (loopback only by default) is not needed.
    let cfg = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .disable_allowed_hosts()
        .with_max_request_body_bytes(25 * 1024 * 1024);
    StreamableHttpService::new(move || Ok(Mcp::new(app.clone())), Default::default(), cfg)
}

/// Resolves `Authorization: Bearer <token>` into the caller, or answers 401.
pub async fn require_token(State(app): State<AppState>, mut req: Request, next: Next) -> Response {
    let raw = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("")
        .trim()
        .to_string();
    match auth::resolve_api_token(&app.db, &raw).await {
        Ok(Some(id)) => {
            req.extensions_mut().insert(Arc::new(id));
            next.run(req).await
        }
        Ok(None) => (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
            "Send an API token from Settings as \"Authorization: Bearer <token>\".",
        )
            .into_response(),
        Err(e) => {
            tracing::error!(error = ?e, "api token lookup failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Clone)]
pub struct Mcp {
    app: AppState,
    tool_router: ToolRouter<Mcp>,
}

type Out = std::result::Result<CallToolResult, ErrorData>;

/// Turns a service result into a tool result. Expected failures become tool
/// errors the assistant can read and act on.
fn reply(r: Result<Value>) -> Out {
    let text = match r {
        Ok(v) => return Ok(CallToolResult::success(vec![ContentBlock::text(v.to_string())])),
        Err(Error::Invalid(m)) => m,
        Err(Error::NotFound) => "Not found in this household.".into(),
        Err(Error::Forbidden) => "Only the household owner can do that.".into(),
        Err(Error::Conflict) => "Someone else changed this since you read it. Read it again and retry.".into(),
        Err(Error::Internal(e)) => {
            tracing::error!(error = ?e, "mcp tool failed");
            "Something went wrong on our side. Try again in a moment.".into()
        }
    };
    Ok(CallToolResult::error(vec![ContentBlock::text(text)]))
}

fn caller(parts: &Parts) -> Result<Arc<Identity>> {
    parts.extensions.get::<Arc<Identity>>().cloned().ok_or(Error::Forbidden)
}

/// The active household, for tools any member may use.
fn household(id: &Identity) -> Result<Uuid> {
    match &id.household {
        Some(h) => Ok(h.id),
        None => Err(Error::Invalid("You're not in a household yet. Use create_household or join_household first.".into())),
    }
}

/// The active household, for tools only its owner may use.
fn owned(id: &Identity) -> Result<Uuid> {
    let hh = household(id)?;
    if !id.owner() {
        return Err(Error::Forbidden);
    }
    Ok(hh)
}

fn date(s: &str, what: &str) -> Result<NaiveDate> {
    parse_date(s).ok_or_else(|| Error::Invalid(format!("{what} must be a date like 2026-03-02")))
}

fn opt_date(s: &Option<String>, what: &str) -> Result<Option<NaiveDate>> {
    s.as_deref().filter(|s| !s.trim().is_empty()).map(|s| date(s, what)).transpose()
}

fn ymd(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn weekday(s: &str) -> Result<Weekday> {
    s.trim().parse::<Weekday>().map_err(|_| Error::Invalid(format!("{s} isn't a weekday. Use names like mon or monday")))
}

// ---------- JSON shapes ----------

fn meal_json(m: &Meal, cat: &Catalog) -> Value {
    json!({
        "id": m.id,
        "date": ymd(m.date),
        "time": m.time,
        "name": m.name(cat),
        "title": m.title,
        "food": cat.name(m.food_id),
        "food_id": m.food_id,
        "servings": m.servings,
        "extras": m.extras.iter().map(|e| json!({ "food": cat.name(e.food_id), "food_id": e.food_id, "servings": e.servings })).collect::<Vec<_>>(),
        "notes": m.notes,
        "link": m.link,
        "repeating": m.series_id.is_some(),
        "version": m.version,
    })
}

fn food_summary(f: &Food) -> Value {
    json!({
        "id": f.id,
        "name": f.name,
        "kind": if f.is_recipe() { "recipe" } else { "ingredient" },
        "tags": f.tags,
        "servings": f.servings,
        "deleted": f.deleted,
    })
}

fn line_json(l: &Line) -> Value {
    json!({ "food_id": l.food_id, "name": l.name, "amount": l.amount, "unit": l.unit, "variant": l.variant, "is_recipe": l.is_recipe })
}

fn agg_json(a: &Agg) -> Value {
    json!({ "food_id": a.food_id, "name": a.name, "amount": a.amount, "unit": a.unit, "variant": a.variant, "review": a.review })
}

fn item_json(i: &crate::store::grocery::Item) -> Value {
    json!({
        "id": i.id,
        "name": i.name,
        "amount": i.amount,
        "unit": i.unit,
        "variant": i.variant_text,
        "note": i.note,
        "cost": i.cost,
        "checked": i.checked,
        "needs_review": grocery::needs_review(i),
        "food_id": i.ingredient_id,
    })
}

/// An item with its ingredient's first tag ("" when none), for grouping.
fn tagged(i: &crate::store::grocery::Item, tags: &std::collections::HashMap<Uuid, String>) -> Value {
    let mut v = item_json(i);
    v["tag"] = json!(i.ingredient_id.and_then(|f| tags.get(&f)).map_or("", String::as_str));
    v
}

// ---------- parameters ----------

#[derive(Deserialize, schemars::JsonSchema)]
pub struct IdParam {
    /// The id, as returned by another tool.
    pub id: Uuid,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct NameParam {
    pub name: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct CodeParam {
    /// The invite code.
    pub code: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ProfileParams {
    /// Display name. Omit to keep.
    pub name: Option<String>,
    /// Sign-in email. Omit to keep.
    pub email: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct InviteParams {
    /// Days until the invite expires (1 to 30). Default 7.
    pub days: Option<i64>,
    /// How many people may use it; 0 or omitted means unlimited.
    pub max_uses: Option<i32>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct RangeParams {
    /// First day, YYYY-MM-DD. Default today.
    pub from: Option<String>,
    /// Last day, inclusive. Default six days after `from`.
    pub to: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ExtraParam {
    /// Food name (or alias).
    pub food: String,
    /// Servings for this recipe; omit to use the meal's servings.
    pub servings: Option<f64>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct MealParams {
    /// Day, YYYY-MM-DD.
    pub date: String,
    /// Time, HH:MM (24 hour).
    pub time: String,
    /// The main food, by name or alias. It must exist in Foods.
    pub food: String,
    /// Servings, above zero.
    pub servings: f64,
    /// Optional title; the meal is named after its foods when empty.
    pub title: Option<String>,
    pub notes: Option<String>,
    /// An http(s) link.
    pub link: Option<String>,
    /// More recipes cooked as part of this meal.
    pub extras: Option<Vec<ExtraParam>>,
    /// "never" (default), "daily" or "weekly".
    pub repeat: Option<String>,
    /// For weekly repeats: days such as ["mon", "thu"]. Default the first meal's weekday.
    pub weekdays: Option<Vec<String>>,
    /// Last day of the repeat, YYYY-MM-DD. Default four weeks on; at most a year.
    pub until: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct MealUpdateParams {
    pub id: Uuid,
    /// The version from get_meal or list_meals. Omit to overwrite whatever is saved.
    pub version: Option<i32>,
    /// For repeating meals: "this" (default), "future" or "all".
    pub scope: Option<String>,
    /// Fields to change; omitted ones keep their current value.
    pub date: Option<String>,
    pub time: Option<String>,
    pub food: Option<String>,
    pub servings: Option<f64>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub link: Option<String>,
    /// Replaces all extra recipes; [] removes them.
    pub extras: Option<Vec<ExtraParam>>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct MealDeleteParams {
    pub id: Uuid,
    /// For repeating meals: "this" (default), "future" or "all".
    pub scope: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct SearchParams {
    /// Matches names, aliases and tags. Empty lists everything.
    pub query: Option<String>,
    pub tag: Option<String>,
    /// "recipe" or "ingredient".
    pub kind: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct FoodGetParams {
    /// The food's id. Give this or `name`.
    pub id: Option<Uuid>,
    /// The food's name or alias.
    pub name: Option<String>,
    /// Scale the ingredient lines to this many servings.
    pub servings: Option<f64>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct IngredientParam {
    /// Amount, above zero. Default 1.
    pub amount: Option<f64>,
    /// Unit such as g, ml, cup, tbsp; empty for a count.
    pub unit: Option<String>,
    /// Ingredient or sub-recipe name. Unknown names become new ingredients.
    pub name: String,
    /// Preparation note, such as "finely chopped".
    pub variant: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct FoodSaveParams {
    /// Omit to create a food; give it to edit one. When editing, omitted
    /// fields keep their current value.
    pub id: Option<Uuid>,
    /// The version from get_food. Omit to overwrite whatever is saved.
    pub version: Option<i32>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    /// Other names the food is found by.
    pub aliases: Option<Vec<String>>,
    /// How many servings the recipe makes. Default 1.
    pub servings: Option<f64>,
    pub prep_min: Option<i32>,
    pub cook_min: Option<i32>,
    /// How much one batch makes, in `unit`.
    pub yield_amount: Option<f64>,
    /// The unit the food is measured in.
    pub unit: Option<String>,
    /// Grams per millilitre, for converting between weight and volume.
    pub density: Option<f64>,
    /// Where the recipe came from (http/https).
    pub source_url: Option<String>,
    /// True when saving a draft from import_recipe.
    pub imported: Option<bool>,
    /// Ingredient lines. Replaces all lines when given.
    pub ingredients: Option<Vec<IngredientParam>>,
    /// Method steps in order. Replaces all steps when given.
    pub steps: Option<Vec<String>>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct UrlParam {
    /// The recipe page's http(s) address.
    pub url: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct RenameParams {
    pub id: Uuid,
    pub name: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct AddItemParams {
    pub list_id: Uuid,
    pub name: String,
    pub amount: Option<f64>,
    pub unit: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct CheckParams {
    pub id: Uuid,
    /// True to tick the item off, false to put it back.
    pub checked: bool,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ItemUpdateParams {
    pub id: Uuid,
    /// Fields to change; omitted ones keep their current value.
    pub name: Option<String>,
    pub amount: Option<f64>,
    pub unit: Option<String>,
    pub variant: Option<String>,
    pub note: Option<String>,
    /// Total price paid for this amount; it becomes the food's latest cost.
    /// Negative clears it.
    pub cost: Option<f64>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ConvertParams {
    pub id: Uuid,
    /// One of the item's conversion targets from get_grocery_item.
    pub unit: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct GenerateParams {
    /// Add one planned meal's ingredients.
    pub meal_id: Option<Uuid>,
    /// Or a food's ingredients, by name or id, at `servings`.
    pub food: Option<String>,
    pub servings: Option<f64>,
    /// Or every meal from `from` to `to` (YYYY-MM-DD), the default when no
    /// meal or food is given.
    pub from: Option<String>,
    pub to: Option<String>,
    /// The list to add to; omit to start a new "Generated list".
    pub list_id: Option<Uuid>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PrepParams {
    pub name: String,
    /// YYYY-MM-DD.
    pub date: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PrepUpdateParams {
    pub id: Uuid,
    pub name: String,
    pub date: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PrepFoodParams {
    pub session_id: Uuid,
    /// The food to prep, by name or alias. Or give `food_id`.
    pub food: Option<String>,
    pub food_id: Option<Uuid>,
    /// Servings to prep; sets them when the food is already in the session.
    pub servings: f64,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PrepFoodRemoveParams {
    pub session_id: Uuid,
    pub food_id: Uuid,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ExportParams {
    /// Any of "foods", "plans", "grocery", "prep". Default all.
    pub sections: Option<Vec<String>>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ImportParams {
    /// A Meals export document, as JSON text.
    pub document: String,
    /// Sections to import: any of "foods", "plans", "grocery", "prep". Default all.
    pub sections: Option<Vec<String>>,
}

fn extras(e: Vec<ExtraParam>) -> Vec<ExtraInput> {
    e.into_iter().map(|e| ExtraInput { food: e.food, servings: e.servings }).collect()
}

fn sections(s: &Option<Vec<String>>) -> Vec<&'static str> {
    match s {
        Some(s) => transfer::pick(s.iter().map(String::as_str)),
        None => transfer::SECTIONS.to_vec(),
    }
}

#[tool_router]
impl Mcp {
    pub fn new(app: AppState) -> Self {
        Mcp { app, tool_router: Self::tool_router() }
    }

    fn today(&self) -> NaiveDate {
        crate::core::today(self.app.cfg.timezone)
    }

    // ---------- account and households ----------

    #[tool(description = "Who you are acting as: account, today's date, the active household and your role in it, and every household you belong to.")]
    async fn whoami(&self, Extension(parts): Extension<Parts>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            Ok(json!({
                "account": { "id": id.account.id, "name": id.account.name, "email": id.account.email },
                "today": ymd(self.today()),
                "timezone": self.app.cfg.timezone.name(),
                "active_household": id.household.as_ref().map(|h| json!({ "id": h.id, "name": h.name, "role": h.role })),
                "households": id.households.iter().map(|h| json!({ "id": h.id, "name": h.name, "role": h.role })).collect::<Vec<_>>(),
            }))
        }.await)
    }

    #[tool(description = "Make another of your households the active one for all following calls.")]
    async fn switch_household(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            auth::switch_household(&self.app.db, &*caller(&parts)?, p.id).await?;
            Ok(json!({ "active_household": p.id }))
        }.await)
    }

    #[tool(description = "Create a new household that you own and make it the active one.")]
    async fn create_household(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<NameParam>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = households::create(&self.app.db, &id.account, &p.name).await?;
            auth::switch_household(&self.app.db, &id, hh).await?;
            Ok(json!({ "household_id": hh }))
        }.await)
    }

    #[tool(description = "Join a household with an invite code and make it the active one.")]
    async fn join_household(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<CodeParam>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = households::join(&self.app.db, &self.app.metrics, &id.account, &p.code).await?;
            auth::switch_household(&self.app.db, &id, hh).await?;
            Ok(json!({ "household_id": hh }))
        }.await)
    }

    #[tool(description = "Change your display name or sign-in email.")]
    async fn update_profile(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<ProfileParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let name = p.name.unwrap_or_else(|| id.account.name.clone());
            let email = p.email.unwrap_or_else(|| id.account.email.clone());
            auth::update_profile(&self.app.db, id.account.id, &name, &email).await?;
            Ok(json!({ "name": name.trim(), "email": email.trim().to_lowercase() }))
        }.await)
    }

    #[tool(description = "The active household's members, and for its owner the open invites.")]
    async fn get_household(&self, Extension(parts): Extension<Parts>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = household(&id)?;
            let members = households::members(&self.app.db, hh).await?;
            let invites = if id.owner() { households::invites(&self.app.db, hh).await? } else { vec![] };
            Ok(json!({
                "household": id.household.as_ref().map(|h| json!({ "id": h.id, "name": h.name })),
                "members": members.iter().map(|m| json!({ "member_id": m.id, "name": m.name, "email": m.email, "role": m.role })).collect::<Vec<_>>(),
                "invites": invites.iter().map(|i| json!({
                    "id": i.id, "code": i.code, "expires_at": i.expires_at, "max_uses": i.max_uses, "use_count": i.use_count,
                })).collect::<Vec<_>>(),
            }))
        }.await)
    }

    #[tool(description = "Rename the active household. Owner only.")]
    async fn rename_household(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<NameParam>) -> Out {
        reply(async {
            let hh = owned(&*caller(&parts)?)?;
            households::rename(&self.app.db, hh, &p.name).await?;
            Ok(json!({ "renamed": true }))
        }.await)
    }

    #[tool(description = "Create an invite code for someone to join the active household as a member. Owner only.")]
    async fn create_invite(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<InviteParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let uses = p.max_uses.unwrap_or(0).clamp(0, 1000);
            households::create_invite(&self.app.db, hh, id.account.id, p.days.unwrap_or(7), uses).await?;
            let inv = households::invites(&self.app.db, hh).await?.into_iter().max_by_key(|i| i.created_at).ok_or(Error::NotFound)?;
            Ok(json!({ "id": inv.id, "code": inv.code, "join_path": format!("{}/join/{}", self.app.cfg.base_path, inv.code), "expires_at": inv.expires_at }))
        }.await)
    }

    #[tool(description = "Revoke an invite by id. Owner only.")]
    async fn revoke_invite(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            households::revoke_invite(&self.app.db, owned(&*caller(&parts)?)?, p.id).await?;
            Ok(json!({ "revoked": p.id }))
        }.await)
    }

    #[tool(description = "Remove a member from the active household, by member_id from get_household. Owner only.")]
    async fn remove_member(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            households::remove_member(&self.app.db, owned(&*caller(&parts)?)?, p.id).await?;
            Ok(json!({ "removed": p.id }))
        }.await)
    }

    #[tool(description = "Hand ownership of the active household to another member (member_id from get_household). You become a member. Owner only.")]
    async fn make_owner(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let members = households::members(&self.app.db, hh).await?;
            let target = members.iter().find(|m| m.id == p.id).ok_or(Error::NotFound)?;
            households::transfer_ownership(&self.app.db, hh, id.account.id, target.account_id).await?;
            Ok(json!({ "owner": target.name }))
        }.await)
    }

    // ---------- plan ----------

    #[tool(description = "Planned meals between two dates, in order. Defaults to the coming week.")]
    async fn list_meals(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<RangeParams>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let from = opt_date(&p.from, "from")?.unwrap_or(self.today());
            let to = opt_date(&p.to, "to")?.unwrap_or(from + TimeDelta::days(6));
            if to < from || (to - from).num_days() > planner::MAX_REPEAT_DAYS {
                return Err(Error::Invalid("Choose a range of up to a year, ending on or after it starts".into()));
            }
            let (meals, cat) = tokio::try_join!(planner::range(&self.app.db, hh, from, to), Catalog::load(&self.app.db, hh))?;
            Ok(json!({ "from": ymd(from), "to": ymd(to), "meals": meals.iter().map(|m| meal_json(m, &cat)).collect::<Vec<_>>() }))
        }.await)
    }

    #[tool(description = "One planned meal with its recipes and, if it repeats, how.")]
    async fn get_meal(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let db = &self.app.db;
            let (m, cat) = tokio::try_join!(planner::get(db, hh, p.id), Catalog::load(db, hh))?;
            let mut out = meal_json(&m, &cat);
            if let Some(s) = m.series_id
                && let Some(s) = planner::series(db, hh, s).await?
            {
                out["repeat"] = json!({
                    "daily": s.daily,
                    "weekdays": s.weekdays.iter().map(|d| d.to_string()).collect::<Vec<_>>(),
                    "start": ymd(s.start),
                    "until": ymd(s.until),
                });
            }
            out["recipes"] = m.recipes().iter().map(|r| json!({ "food": cat.name(r.food_id), "food_id": r.food_id, "servings": r.servings })).collect();
            Ok(out)
        }.await)
    }

    #[tool(description = "Plan a meal, optionally repeating daily or weekly. Foods are named and must exist in Foods. Owner only.")]
    async fn create_meal(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<MealParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let repeat = match p.repeat.as_deref().unwrap_or("never") {
                "never" | "" => Repeat::Never,
                "daily" => Repeat::Daily,
                "weekly" => Repeat::Weekly(p.weekdays.unwrap_or_default().iter().map(|d| weekday(d)).collect::<Result<_>>()?),
                _ => return Err(Error::Invalid("repeat must be never, daily or weekly".into())),
            };
            let input = MealInput {
                date: Some(date(&p.date, "date")?),
                time: p.time,
                food: p.food,
                servings: Some(p.servings),
                title: p.title.unwrap_or_default(),
                notes: p.notes.unwrap_or_default(),
                link: p.link.unwrap_or_default(),
                extras: extras(p.extras.unwrap_or_default()),
                repeat,
                until: opt_date(&p.until, "until")?,
            };
            let meal = planner::create(&self.app.db, hh, id.account.id, &input).await?;
            Ok(json!({ "id": meal }))
        }.await)
    }

    #[tool(description = "Change a planned meal. Only the given fields change. Owner only.")]
    async fn update_meal(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<MealUpdateParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let db = &self.app.db;
            let (cur, cat) = tokio::try_join!(planner::get(db, hh, p.id), Catalog::load(db, hh))?;
            let input = MealInput {
                date: Some(match &p.date { Some(d) => date(d, "date")?, None => cur.date }),
                time: p.time.unwrap_or(cur.time.clone()),
                food: p.food.unwrap_or_else(|| cat.name(cur.food_id)),
                servings: Some(p.servings.unwrap_or(cur.servings)),
                title: p.title.unwrap_or(cur.title.clone()),
                notes: p.notes.unwrap_or(cur.notes.clone()),
                link: p.link.unwrap_or(cur.link.clone()),
                extras: match p.extras {
                    Some(e) => extras(e),
                    None => cur.extras.iter().map(|e| ExtraInput { food: cat.name(e.food_id), servings: e.servings }).collect(),
                },
                ..Default::default()
            };
            let scope = Scope::parse(p.scope.as_deref().unwrap_or(""));
            planner::update(db, &self.app.metrics, hh, id.account.id, p.id, p.version.unwrap_or(cur.version), scope, &input).await?;
            Ok(json!({ "updated": p.id }))
        }.await)
    }

    #[tool(description = "Remove a planned meal, or for a repeating meal also the later or all occurrences. Owner only.")]
    async fn delete_meal(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<MealDeleteParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let scope = Scope::parse(p.scope.as_deref().unwrap_or(""));
            planner::delete(&self.app.db, owned(&id)?, id.account.id, p.id, scope).await?;
            Ok(json!({ "deleted": p.id }))
        }.await)
    }

    // ---------- foods ----------

    #[tool(description = "Search the household's foods (recipes and ingredients) by name, alias or tag.")]
    async fn search_foods(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<SearchParams>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let cat = Catalog::load(&self.app.db, hh).await?;
            let kind = p.kind.filter(|k| matches!(k.as_str(), "recipe" | "ingredient")).unwrap_or_default();
            let filter = Filter { query: p.query.unwrap_or_default().trim().to_string(), tag: p.tag.unwrap_or_default(), kind };
            let all = cat.search(&filter);
            Ok(json!({
                "total": all.len(),
                "foods": all.iter().take(SEARCH_LIMIT).map(|f| food_summary(f)).collect::<Vec<_>>(),
                "tags": cat.tags(),
            }))
        }.await)
    }

    #[tool(description = "A food's details: ingredient lines scaled to servings, steps, cost estimate, latest price and the recipes that use it.")]
    async fn get_food(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<FoodGetParams>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let cat = Catalog::load(&self.app.db, hh).await?;
            let f = match (p.id, &p.name) {
                (Some(id), _) => cat.get(id),
                (None, Some(n)) => cat.find(n),
                (None, None) => return Err(Error::Invalid("Give the food's id or name".into())),
            }
            .ok_or(Error::NotFound)?;
            let servings = p.servings.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(f.servings);
            let est = cat.estimate_servings(f.id, servings);
            let mut out = food_summary(f);
            out["description"] = json!(f.description);
            out["aliases"] = json!(f.aliases);
            out["prep_min"] = json!(f.prep_min);
            out["cook_min"] = json!(f.cook_min);
            out["yield_amount"] = json!(f.yield_amount);
            out["unit"] = json!(f.unit);
            out["density"] = json!(f.density);
            out["source_url"] = json!(f.source_url);
            out["version"] = json!(f.version);
            out["scaled_to_servings"] = json!(servings);
            out["ingredients"] = cat.lines(f.id, servings).iter().map(line_json).collect();
            out["steps"] = json!(foods::steps(&self.app.db, hh, f.id).await?);
            out["estimated_cost"] = if est.known() { json!({ "total": est.total, "partial": est.partial() }) } else { Value::Null };
            out["latest_price"] = cat.cost_of(f.id).map_or(Value::Null, |c| json!({ "total": c.total, "amount": c.amount, "unit": c.unit }));
            out["used_in"] = cat.used_in(f.id).iter().map(|u| json!({ "id": u.id, "name": u.name })).collect();
            Ok(out)
        }.await)
    }

    #[tool(description = "Create a food, or edit one by id (omitted fields keep their value). Ingredient names that don't exist yet become new ingredients. Owner only.")]
    async fn save_food(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<FoodSaveParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let db = &self.app.db;
            let (mut input, existing) = match p.id {
                Some(fid) => {
                    let cat = Catalog::load(db, hh).await?;
                    let f = cat.get(fid).filter(|f| !f.deleted).ok_or(Error::NotFound)?;
                    (FoodInput::from_food(f, &cat, foods::steps(db, hh, fid).await?), Some((fid, p.version.unwrap_or(f.version))))
                }
                None => (FoodInput { servings: 1.0, ..Default::default() }, None),
            };
            if let Some(v) = p.name { input.name = v }
            if let Some(v) = p.description { input.description = v }
            if let Some(v) = p.tags { input.tags = v }
            if let Some(v) = p.aliases { input.aliases = v }
            if let Some(v) = p.servings { input.servings = v }
            if let Some(v) = p.prep_min { input.prep_min = v }
            if let Some(v) = p.cook_min { input.cook_min = v }
            if p.yield_amount.is_some() { input.yield_amount = p.yield_amount }
            if let Some(v) = p.unit { input.unit = v }
            if p.density.is_some() { input.density = p.density }
            if let Some(v) = p.source_url { input.source_url = v }
            input.imported = p.imported.unwrap_or(false);
            if let Some(lines) = p.ingredients {
                input.lines = lines
                    .into_iter()
                    .map(|l| {
                        let amount = l.amount.unwrap_or(1.0);
                        if !(amount.is_finite() && amount > 0.0) {
                            return Err(Error::Invalid(format!("Check the amount for {}.", l.name.trim())));
                        }
                        Ok(LineInput { amount, unit: l.unit.unwrap_or_default(), name: l.name, variant: l.variant.unwrap_or_default() })
                    })
                    .collect::<Result<_>>()?;
            }
            if let Some(v) = p.steps { input.steps = v }
            let saved = foods::save(db, &self.app.metrics, hh, id.account.id, existing, input).await?;
            Ok(json!({ "id": saved.id, "warning": saved.warning }))
        }.await)
    }

    #[tool(description = "Remove a food from Foods. Meals and lists that used it keep showing it. Owner only.")]
    async fn delete_food(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            foods::delete(&self.app.db, owned(&id)?, id.account.id, p.id).await?;
            Ok(json!({ "deleted": p.id }))
        }.await)
    }

    #[tool(description = "Read a recipe from a web page into a draft food. Nothing is saved: review it, then call save_food with the fields and imported=true (and the food's id to refresh an existing one). Owner only.")]
    async fn import_recipe(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<UrlParam>) -> Out {
        reply(async {
            owned(&*caller(&parts)?)?;
            let d = recipe_import::fetch(&self.app.metrics, p.url.trim()).await?;
            Ok(json!({
                "name": d.name,
                "description": d.description,
                "tags": d.tags,
                "servings": d.servings,
                "prep_min": d.prep_min,
                "cook_min": d.cook_min,
                "source_url": d.source_url,
                "ingredients": d.lines.iter().map(|l| json!({ "amount": l.amount, "unit": l.unit, "name": l.name, "variant": l.variant })).collect::<Vec<_>>(),
                "steps": d.steps,
            }))
        }.await)
    }

    // ---------- grocery ----------

    #[tool(description = "The household's grocery lists with how many items are ticked off.")]
    async fn list_grocery_lists(&self, Extension(parts): Extension<Parts>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let lists = grocery::lists(&self.app.db, hh).await?;
            Ok(json!(lists.iter().map(|l| json!({ "id": l.id, "name": l.name, "items": l.total, "checked": l.checked, "created_at": l.created_at })).collect::<Vec<_>>()))
        }.await)
    }

    #[tool(description = "A grocery list's open and ticked-off items.")]
    async fn get_grocery_list(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let v = grocery::list(&self.app.db, hh, p.id).await?;
            Ok(json!({
                "id": v.list.id,
                "name": v.list.name,
                "open": v.open.iter().map(|i| tagged(i, &v.tags)).collect::<Vec<_>>(),
                "done": v.done.iter().map(|i| tagged(i, &v.tags)).collect::<Vec<_>>(),
            }))
        }.await)
    }

    #[tool(description = "One grocery item with where its amount came from and the units it can be converted to.")]
    async fn get_grocery_item(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let v = grocery::item(&self.app.db, hh, p.id).await?;
            let mut out = item_json(&v.item);
            out["list_id"] = json!(v.item.list_id);
            out["list"] = json!(v.item.list_name);
            out["sources"] = v.sources.iter().map(|s| json!({
                "meal": s.meal, "meal_date": s.meal_date.map(ymd), "recipe": s.recipe, "amount": s.amount, "unit": s.unit, "variant": s.variant,
            })).collect();
            out["convert_to"] = json!(v.targets);
            Ok(out)
        }.await)
    }

    #[tool(description = "Tick a grocery item off, or put it back. Any member.")]
    async fn check_grocery_item(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<CheckParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            grocery::set_checked(&self.app.db, household(&id)?, id.account.id, p.id, p.checked).await?;
            Ok(json!({ "id": p.id, "checked": p.checked }))
        }.await)
    }

    #[tool(description = "Start an empty grocery list. Owner only.")]
    async fn create_grocery_list(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<NameParam>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let list = grocery::create_list(&self.app.db, owned(&id)?, id.account.id, &p.name).await?;
            Ok(json!({ "id": list }))
        }.await)
    }

    #[tool(description = "Rename a grocery list. Owner only.")]
    async fn rename_grocery_list(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<RenameParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            grocery::rename_list(&self.app.db, owned(&id)?, id.account.id, p.id, &p.name).await?;
            Ok(json!({ "renamed": p.id }))
        }.await)
    }

    #[tool(description = "Delete a grocery list. Owner only.")]
    async fn delete_grocery_list(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            grocery::delete_list(&self.app.db, owned(&id)?, id.account.id, p.id).await?;
            Ok(json!({ "deleted": p.id }))
        }.await)
    }

    #[tool(description = "Add an item to a grocery list by hand. Owner only.")]
    async fn add_grocery_item(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<AddItemParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let unit = p.unit.unwrap_or_default();
            grocery::add_item(&self.app.db, owned(&id)?, id.account.id, p.list_id, &p.name, p.amount, &unit).await?;
            Ok(json!({ "added": p.name.trim() }))
        }.await)
    }

    #[tool(description = "Edit a grocery item on its list (not the source food). Recording a cost updates the food's latest price. Owner only.")]
    async fn update_grocery_item(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<ItemUpdateParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let cur = grocery::item(&self.app.db, hh, p.id).await?.item;
            let (name, unit) = (p.name.unwrap_or(cur.name), p.unit.unwrap_or(cur.unit));
            let (variant, note) = (p.variant.unwrap_or(cur.variant_text), p.note.unwrap_or(cur.note));
            let edit = ItemEdit {
                name: &name,
                amount: p.amount.unwrap_or(cur.amount),
                unit: &unit,
                variant: &variant,
                note: &note,
                cost: match p.cost {
                    Some(c) if c < 0.0 => None,
                    Some(c) => Some(c),
                    None => cur.cost,
                },
            };
            grocery::update_item(&self.app.db, hh, id.account.id, p.id, &edit).await?;
            Ok(json!({ "updated": p.id }))
        }.await)
    }

    #[tool(description = "Convert a grocery item's amount to another unit. Owner only.")]
    async fn convert_grocery_item(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<ConvertParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            grocery::convert_item(&self.app.db, owned(&id)?, id.account.id, p.id, &p.unit).await?;
            Ok(json!({ "converted": p.id, "unit": units::normalize(&p.unit) }))
        }.await)
    }

    #[tool(description = "Remove an item from its grocery list. Owner only.")]
    async fn delete_grocery_item(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            grocery::delete_item(&self.app.db, owned(&id)?, id.account.id, p.id).await?;
            Ok(json!({ "deleted": p.id }))
        }.await)
    }

    #[tool(description = "Add the combined ingredients of planned meals (a date range or one meal) or of a food to a grocery list, merging with matching open items. Owner only.")]
    async fn generate_grocery_list(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<GenerateParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let what = if let Some(m) = p.meal_id {
                Target::Meal(Some(m))
            } else if let Some(food) = p.food {
                Target::Food { food, servings: p.servings }
            } else {
                let from = opt_date(&p.from, "from")?.unwrap_or(self.today());
                Target::Range { from: Some(from), to: Some(opt_date(&p.to, "to")?.unwrap_or(from + TimeDelta::days(6))) }
            };
            let (list, n) = grocery::generate(&self.app.db, &self.app.metrics, hh, id.account.id, what, p.list_id).await?;
            Ok(json!({ "list_id": list, "items_added_or_topped_up": n }))
        }.await)
    }

    // ---------- prep ----------

    #[tool(description = "The household's prep sessions (batch cooking), newest first.")]
    async fn list_prep_sessions(&self, Extension(parts): Extension<Parts>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let s = prep::sessions(&self.app.db, hh, self.today()).await?;
            Ok(json!(s.iter().map(|s| json!({ "id": s.id, "name": s.name, "date": ymd(s.session_date), "foods": s.food_count })).collect::<Vec<_>>()))
        }.await)
    }

    #[tool(description = "A prep session: each food with scaled ingredient lines and steps, plus the combined shopping totals.")]
    async fn get_prep_session(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            let hh = household(&*caller(&parts)?)?;
            let v = prep::view(&self.app.db, hh, p.id).await?;
            Ok(json!({
                "id": v.session.id,
                "name": v.session.name,
                "date": ymd(v.session.session_date),
                "foods": v.foods.iter().map(|f| json!({
                    "food_id": f.food.id, "name": f.food.name, "servings": f.servings,
                    "ingredients": f.lines.iter().map(line_json).collect::<Vec<_>>(), "steps": f.steps,
                })).collect::<Vec<_>>(),
                "totals": v.totals.iter().map(agg_json).collect::<Vec<_>>(),
            }))
        }.await)
    }

    #[tool(description = "Start a prep session. Owner only.")]
    async fn create_prep_session(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<PrepParams>) -> Out {
        reply(async {
            let s = prep::create(&self.app.db, owned(&*caller(&parts)?)?, &p.name, &p.date).await?;
            Ok(json!({ "id": s }))
        }.await)
    }

    #[tool(description = "Rename or re-date a prep session. Owner only.")]
    async fn update_prep_session(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<PrepUpdateParams>) -> Out {
        reply(async {
            prep::update(&self.app.db, owned(&*caller(&parts)?)?, p.id, &p.name, &p.date).await?;
            Ok(json!({ "updated": p.id }))
        }.await)
    }

    #[tool(description = "Delete a prep session. Owner only.")]
    async fn delete_prep_session(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<IdParam>) -> Out {
        reply(async {
            prep::delete(&self.app.db, owned(&*caller(&parts)?)?, p.id).await?;
            Ok(json!({ "deleted": p.id }))
        }.await)
    }

    #[tool(description = "Add a food to a prep session, or change its servings there. Owner only.")]
    async fn set_prep_food(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<PrepFoodParams>) -> Out {
        reply(async {
            let hh = owned(&*caller(&parts)?)?;
            prep::set_food(&self.app.db, hh, p.session_id, p.food.as_deref().unwrap_or(""), p.food_id, Some(p.servings)).await?;
            Ok(json!({ "session_id": p.session_id, "servings": p.servings }))
        }.await)
    }

    #[tool(description = "Take a food out of a prep session. Owner only.")]
    async fn remove_prep_food(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<PrepFoodRemoveParams>) -> Out {
        reply(async {
            prep::remove_food(&self.app.db, owned(&*caller(&parts)?)?, p.session_id, p.food_id).await?;
            Ok(json!({ "removed": p.food_id }))
        }.await)
    }

    // ---------- data ----------

    #[tool(description = "Export the household's data as a Meals JSON document. Owner only.")]
    async fn export_data(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<ExportParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let chosen = sections(&p.sections);
            if chosen.is_empty() {
                return Err(Error::Invalid("Choose at least one of foods, plans, grocery, prep".into()));
            }
            let name = id.household.as_ref().map_or("", |h| h.name.as_str());
            let doc = transfer::export(&self.app.db, hh, name, &chosen).await?;
            Ok(serde_json::to_value(doc).map_err(anyhow::Error::from)?)
        }.await)
    }

    #[tool(description = "Import a Meals JSON export into the active household. Existing records are kept; the report lists what was added or skipped. Owner only.")]
    async fn import_data(&self, Extension(parts): Extension<Parts>, Parameters(p): Parameters<ImportParams>) -> Out {
        reply(async {
            let id = caller(&parts)?;
            let hh = owned(&id)?;
            let chosen = sections(&p.sections);
            if chosen.is_empty() {
                return Err(Error::Invalid("Choose at least one of foods, plans, grocery, prep".into()));
            }
            let rep = transfer::import(&self.app.db, &self.app.metrics, hh, id.account.id, p.document.as_bytes(), &chosen).await?;
            Ok(json!({
                "sections": rep.sections.iter().map(|s| json!({ "section": s.section, "added": s.added, "updated": s.updated, "skipped": s.skipped })).collect::<Vec<_>>(),
                "notes": rep.notes,
                "more_notes": rep.more,
            }))
        }.await)
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Mcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("meals", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}
