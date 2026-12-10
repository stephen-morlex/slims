use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    admin_units, audit_trails, auth_sessions, case_assignments, case_consultations, case_deadlines, case_decisions,
    case_steps, case_types, cases, certificate_verifications, certificates, conflict_declarations,
    consultation_closures, consultation_objections, consultation_signatories, dashboard, deadline_alerts,
    decision_outcomes, devices, documents, folio_certificates, folios, identity_evidence, locales, login_codes,
    map_tiles, maps, parcel_locks, parcel_rights, parcel_searches, parcels, parties, party_members, protected_layers,
    role_assignments, rule_sets, sync_monitor, users, welcome, work_queues, zoning_plans,
};
use crate::http::middleware::track_activity;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.post("/locale", locales::store);
    route
        .get("/verify/{token}", certificate_verifications::show)
        .middleware(Throttle::per_minute(60));

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth_sessions::create);
        route.post("/login", auth_sessions::store);
        route.get("/login/code", login_codes::create);
        route.post("/login/code", login_codes::store);
    });

    route.middleware((Authenticate, track_activity)).group(|route| {
        route.post("/logout", auth_sessions::destroy);
        route.get("/dashboard", dashboard::show);

        route.get("/users", users::index);
        route.post("/users/{user}/role-assignments", role_assignments::store);
        route.delete("/role-assignments/{assignment}", role_assignments::destroy);

        route.get("/cases", cases::index);
        route.post("/cases", cases::store);
        route.get("/cases/{case}", cases::show);
        route.post("/cases/{case}/assignment", case_assignments::store);
        route.post("/cases/{case}/steps", case_steps::store);
        route.post("/cases/{case}/decisions", case_decisions::store);
        route.post("/cases/{case}/deadlines", case_deadlines::store);
        route.patch("/cases/{case}/deadlines/{deadline}", case_deadlines::update);
        route.get("/work-queue", work_queues::index);
        route.post("/cases/{case}/consultations", case_consultations::store);
        route.get("/cases/{case}/consultations/{consultation}", case_consultations::show);
        route.patch("/cases/{case}/consultations/{consultation}", case_consultations::update);
        route.post(
            "/cases/{case}/consultations/{consultation}/signatories",
            consultation_signatories::store,
        );
        route.post(
            "/cases/{case}/consultations/{consultation}/objections",
            consultation_objections::store,
        );
        route.patch(
            "/cases/{case}/consultations/{consultation}/objections/{objection}",
            consultation_objections::update,
        );
        route.post(
            "/cases/{case}/consultations/{consultation}/closure",
            consultation_closures::store,
        );
        route.get("/deadline-alerts", deadline_alerts::index);
        route.patch("/deadline-alerts/{alert}", deadline_alerts::update);
        route.post("/cases/{case}/conflict-declarations", conflict_declarations::store);

        route.get("/rule-sets", rule_sets::index);
        route.post("/rule-sets", rule_sets::store);
        route.post("/decisions/{decision}/outcome", decision_outcomes::store);

        route.get("/audit/{entity_type}/{entity_id}", audit_trails::show);

        route.get("/admin-units", admin_units::index);
        route.get("/devices", devices::index);
        route.post("/devices", devices::store);
        route.post("/devices/{device}/revocation", devices::revoke);
        route.get("/sync", sync_monitor::show);
        route.get("/protected-layers", protected_layers::index);
        route.get("/case-types", case_types::index);

        route.get("/parcel-locks", parcel_locks::index);
        route.post("/parcel-locks", parcel_locks::store);
        route.delete("/parcel-locks/{lock}", parcel_locks::destroy);

        route.get("/map", maps::show);
        route.get("/map/tiles/{layer}/{z}/{x}/{y}", map_tiles::show);
        route.get("/map/parcels", parcel_searches::index);

        route.get("/parcels/{parcel}", parcels::show);
        route.post("/parcels/{parcel}/surveys", parcels::survey);
        route.post("/parcels/{parcel}/rights", parcel_rights::store);

        route.get("/folios", folios::index);
        route.get("/folios/{folio}", folios::show);
        route.post("/folios/{folio}/certificates", folio_certificates::store);
        route.get("/certificates/{certificate}", certificates::show);

        route.get("/parties", parties::index);
        route.get("/parties/new", parties::create);
        route.post("/parties", parties::store);
        route.get("/parties/{party}", parties::show);
        route.post("/parties/{party}/members", party_members::store);
        route
            .post("/parties/{party}/identity-evidence", identity_evidence::store)
            .middleware(documents::upload_limit());
        route.get("/zoning-plans", zoning_plans::index);
        route.get("/zoning-plans/new", zoning_plans::create);
        route.post("/zoning-plans", zoning_plans::store);
        route.get("/zoning-plans/{plan}", zoning_plans::show);

        route.get("/documents/new", documents::create);
        route
            .post("/documents", documents::store)
            .middleware(documents::upload_limit());
        route.get("/documents/{document}", documents::show);
        route.get("/documents/{document}/file", documents::download);
        route.post("/documents/{document}/transcripts", documents::transcribe);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
