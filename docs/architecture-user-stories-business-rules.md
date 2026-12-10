# SLIMS: Architecture plan, user stories and business rules

Dec 4, 2026 · @Morlex

## How to read this

SLIMS is built in 13 phases (0 to 12) and 121 backlog items, from foundation to national go-live; the spike has finished 27 of them and started 8 more. Everything here traces back to the [Delivery Plan](https://claude.ai/artifact/7AArmSW5irakPRQJM36Doj) and the [Land Act, 2009](https://faolex.fao.org/docs/pdf/ssd181072.pdf).

- **Architecture** says how the system is cut into contexts, crates, tiers and data stores.
- **Build backlog** is the ordered to-do list. Each item has an ID (for example `B3.4`), what it depends on, and a status.
- **User stories** are grouped by role. Each has acceptance criteria written as checks a tester can run.
- **Business rules** are numbered by module (for example `BR-ALC-03`). Each cites the Act section it implements and says whether the number in it is fixed in law or a regulation parameter (kept in versioned rule tables under s.101).

Status legend used throughout:

| Status | Meaning |
| --- | --- |
| Done (spike) | Built and tested in the current spike (`slims-spike`), worth keeping as is |
| Partial | A first cut exists in the spike but needs more work before production |
| To do | Not started |

Section references follow the Delivery Plan's provision map. They should be checked line by line by the programme's legal adviser before rules are frozen (see Open questions).

## Target architecture

One Laravel Rust binary runs at every tier (county relay, state hub, national registry) in a mode chosen by config, and one set of framework-free crates holds the Act's rules so the Tauri field app enforces exactly what the server does. Every change to land is a signed, hash-chained event; tables are projections of those events.

&#91;embedded content: SLIMS tiers · events flow up, locks and rules flow down\]

Officers keep working at every tier through outages; only a rights-changing approval waits for the state hub's lock.

### Tiers and what each owns

| Tier | Runs | Owns (authoritative for) | Works offline? |
| --- | --- | --- | --- |
| Field tablet (boma, payam) | Tauri 2 app, SQLite/SpatiaLite, shared crates | Its own outbox chain; draft applications, surveys, consultations, inspections | Fully |
| County relay | Laravel Rust binary (county mode), PostgreSQL/PostGIS, queue worker, scheduler, Inertia UI on LAN | County cases, county copy of parcels, inbox from enrolled devices | Fully; forwards when a link exists |
| State hub | Same binary (state mode) | Parcel locks, registration, titles, approvals, state GIS and zoning | Needs link to counties only to receive bundles |
| National registry and DR | Same binary (national mode), MinIO, SMS/USSD gateway, payments | Authoritative LADM database, public portal (Inertia SSR), analytics, audit replica | No (data centre) |

### Bounded contexts

Each context is a folder of actions, handlers, models and Inertia pages in the app crate, plus rules in a shared crate when the field app needs them.

| Context | Responsibility | Shared crate | Key tables |
| --- | --- | --- | --- |
| Identity and access | Users, roles, jurisdictions, device enrolment, two-person rule, conflict-of-interest declarations | `signing` | users, roles, role\_assignments, jurisdictions, devices, coi\_declarations |
| Parties | Persons, groups, communities, companies, membership and trustees | `ladm-domain` | parties, group\_members, identity\_evidence |
| Cadastre and GIS | Parcels, surveys, admin units, zoning and protected layers, overlaps | `ladm-domain`, `land-rules` | parcels, parcel\_versions, surveys, spatial\_conflicts, admin\_units, zones, protected\_layers |
| Registry (RRR) | Folios, rights, restrictions, encumbrances, titles, transfers, succession | `ladm-domain`, `land-rules` | folios, rights, encumbrances, titles, instruments |
| Case engine | One generic case with typed steps, deadlines, assignees, decisions, notices, consultations, objections | `land-rules` | cases, case\_steps, decisions, consultations, public\_notices, objections |
| Customary and community | Community land enquiry, TA allocations and cancellations, customary certificates | `land-rules` | community\_enquiries, customary\_allocations |
| Allocation and leasing | Applications, eligibility, ceilings, threshold routing, leases, rent schedules | `land-rules` | applications, leases, rent\_schedules |
| Permitting | Building, change of use, subdivision, land-use permits and plan review | `land-rules` | permits, plan\_reviews, permit\_conditions |
| Inspections and enforcement | Inspections, complaints, notices, offences, court referrals | `land-rules` | inspections, complaints, enforcement\_actions, notices |
| Disputes and appeals | Mediation, arbitration, appeals, caveats, awards | `land-rules` | disputes, dispute\_stages, caveats, awards |
| Investment and expropriation | Investor files, ESIA, benefit agreements, expropriation, census, valuation, compensation, resettlement | `land-rules` | investment\_files, esias, expropriations, affected\_persons, valuations, compensation\_payments, resettlement\_plans |
| Revenue | Fee schedules, invoices, receipts, ground rent ledger, reconciliation | `land-rules` | fee\_schedules, invoices, payments, ledger\_entries |
| Documents and evidence | Files, hashes, audio with transcripts, generated certificates and notices | `signing` | documents, document\_links |
| Rules and configuration | Versioned, dated regulation parameters (s.101) | `land-rules` | rule\_sets, rule\_parameters |
| Sync | Outbox, inbox, bundles, USB courier, parcel locks, replay | `sync-core` | sync\_outbox, sync\_inbox, parcel\_locks, chain\_heads |
| Audit and transparency | Append-only audit log, anomaly detection, public statistics | `signing` | audit\_events, anomaly\_flags, published\_reports |
| Public channels | Portal, SMS, USSD, title verification, objections | none | portal\_sessions, sms\_messages |

### Cross-cutting design decisions

1. **Events first.** Every write is a `LandEvent` in an envelope signed by the device or relay key and chained to the previous one. Tables are rebuilt from events on replay. Nothing is deleted; corrections are new events with a reason and a second approver.
2. **Case engine, not one workflow per law.** Each procedure in the Act is a case type defined as data: steps, required evidence, deadlines, approver role and jurisdiction, and the rule checks that must pass before a step can close. New procedures are configuration plus a small action, not a new module.
3. **Rights change only under a lock.** Low-risk events are accepted offline. A rights-changing event (allocation approval, registration, transfer, caveat, cancellation) needs a parcel lock issued by the state hub and is applied only if that office still holds it.
4. **Rules as versioned data.** Ceilings, fees, notice periods and tolerances live in dated rule sets. Each decision records the rule set version it was checked against, so an old decision can be re-explained after a regulation changes.
5. **Geography-scoped authority.** Every role assignment carries a jurisdiction (state, county, payam, boma). Policies check both role and jurisdiction, and the proposer of a decision can never be its approver.
6. **Fit-for-purpose spatial data.** A parcel can start as a point or a sketch and be upgraded to handheld GPS, imagery or precise survey. Each version keeps its survey method and accuracy.
7. **Personal data minimised on public channels.** The portal and USSD show parcel status, notices and title validity, never owners' personal details unless the board decides otherwise.

### Technology

| Layer | Choice |
| --- | --- |
| Server | Laravel Rust (routing, handlers, models, migrations, queues, scheduler, policies, auth), pinned 0.x version |
| Web UI | Inertia.js, React, shadcn/ui, Tailwind, Vite; SSR for the public portal only |
| Maps | MapLibre GL JS, Martin vector tiles over PostGIS, QGIS for surveyors |
| Data | PostgreSQL + PostGIS (`postgis` schema, `ST_*` via raw SQL); SQLite/SpatiaLite on tablets |
| Field app | Tauri 2 on Android, same React components, shared Rust crates |
| Files | S3-compatible disk on MinIO, SHA-256 stored with each document |
| Messaging | SMS and USSD through a local aggregator; mobile money and bank APIs for payments |
| Testing | `cargo test` with database refresh; sync tests replaying bundles over a simulated bad link; CI on a PostGIS service container |

## Build backlog

Build in 13 phases (0 to 12) and 121 items, in dependency order: platform, sync, cadastre and registry first, because no allocation, permit or dispute can exist without a parcel and a right to attach it to. The spike has finished 12 items and started 9; the next items to pick up are B1.5 to B1.10 (auth, roles, two-person rule, audit, rule sets) and B2.7 to B2.13 (sync hardening).

Phases 3, 4 and 5 overlap: build the case engine core (B5.1, B5.2) alongside Phase 3, since registration and conflict cases run on it. Phase 7 (field app) starts once B2.1 to B2.6 are stable. Phase 0 is legal and governance work that runs beside Phase 1.

### Phase 0: Legal, governance and design (months 1 to 6, runs beside Phase 1)

Gate: s.101 regulation drafted, pilot MoUs signed, LADM profile and rule catalogue approved.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B0.1 | Draft s.101 regulation making the electronic register, e-signatures and digital certificates authoritative |  | To do |
| B0.2 | Rule catalogue sign-off: every BR in this doc confirmed or corrected by the legal adviser |  | To do |
| B0.3 | LADM country profile: party types, right types, admin units (state, county, payam, boma) |  | Partial |
| B0.4 | Decide the s.51 appeal route and the treatment of post-window s.78 restitution claims | B0.2 | To do |
| B0.5 | Pilot state and two counties chosen; baseline of paper registries and existing GIS |  | To do |
| B0.6 | Fee schedule and ground-rent tables agreed with Finance (s.97, s.100) | B0.2 | To do |

### Phase 1: Platform foundation

Gate: one deployable binary per tier, CI green, users can sign in with a jurisdiction-scoped role.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B1.1 | Cargo workspace with framework-free shared crates (ladm-domain, land-rules, signing, sync-core) |  | Done (spike) |
| B1.2 | CI on a PostGIS service container running cargo test |  | Done (spike) |
| B1.3 | PostGIS in its own schema with a thin raw-SQL spatial module |  | Done (spike) |
| B1.4 | Tier mode config (county, state, national) selecting routes, jobs and authority |  | Done |
| B1.5 | Authentication, sessions, password and OTP login; dormant accounts disabled after 60 days. The SMS code step is switchable with `LOGIN_SMS_CODE` and is currently off, so a correct email and password signs straight in (rate limit and audit entry unchanged) |  | Done (SMS step off until delivery is in place) |
| B1.6 | Roles, jurisdictions and policies (role x geography); seed the 15 roles in this doc | B1.5 | Done |
| B1.7 | Two-person rule and self-approval block on every decision | B1.6 | Done |
| B1.8 | Conflict-of-interest declaration captured before an officer decides a case | B1.6 | Done |
| B1.9 | Append-only audit log of every request that changes data, signed and replicated | B1.5 | Done |
| B1.10 | Versioned rule sets (rule\_sets, rule\_parameters) replacing env-based thresholds |  | Done |
| B1.11 | Document store on MinIO with SHA-256 hashing and audio support |  | Done |
| B1.12 | App shell: Inertia layout, shadcn/ui, English and Arabic, low-bandwidth asset budget |  | Done (every signed-in page on the shadcn/ui starter kit in English and Arabic; the public Welcome page is separate) |

### Phase 2: Sync and offline core

Gate: a county relay and two devices converge over a deliberately bad link and a USB courier, with no double grant.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B2.1 | Signed, hash-chained envelopes and device outbox (sync-core) |  | Done (spike) |
| B2.2 | Device enrolment with public key; unenrolled devices refused |  | Done (spike) |
| B2.3 | Bundle receive endpoint: dedupe, gap detection, tamper detection, per-event outcome |  | Done (spike) |
| B2.4 | Relay outbox, pending bundle and forward marking |  | Done (spike) |
| B2.5 | Parcel locks: acquire, release, expiry and takeover, one active lock per parcel |  | Done (spike) |
| B2.6 | Rights-changing events applied only under the office's lock, lock consumed on use |  | Done (spike) |
| B2.7 | Device revocation, key rotation and refusal of bundles signed after revocation | B2.2 | Done |
| B2.8 | Relay-to-state and state-to-national forwarding jobs on the scheduler | B2.4 | Done |
| B2.9 | Downstream sync: state pushes locks, rule sets, reference layers and decisions to relays and devices | B2.8 | Partial (reference layers not yet pushed) |
| B2.10 | Encrypted USB courier export and import | B2.3 | Done |
| B2.11 | Replay: rebuild a relay or hub from the upstream event log | B2.8 | Done |
| B2.12 | Lock request and release from the field and relay UI, with case reference and expiry warnings | B2.5 | Partial (relay UI done; field app in B7) |
| B2.13 | Event types for every module (extend LandEvent beyond ParcelRecorded and RightGranted) |  | Done |
| B2.14 | Sync monitoring dashboard: chain heads, lag per device, conflicts, rejected events | B2.8 | Done |

### Phase 3: Cadastre and GIS

Gate: pilot parcels load from the field, overlaps open conflict cases, protected layers block applications.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B3.1 | Parcels table with land class, survey method, area, admin units and validity check |  | Done (spike) |
| B3.2 | Overlap detection with tolerance opening spatial conflict cases |  | Done (spike) |
| B3.3 | Parcel versions: geometry upgrade (sketch to GPS to precise) with accuracy and reason | B3.1 | Done |
| B3.4 | Admin unit boundaries (state, county, payam, boma) and automatic assignment from geometry. Units carry English and Arabic names and a MultiPolygon boundary, and each sits exactly one level below its parent. `admin-units:import file.geojson` loads them. A new or resurveyed parcel is filed under the units its boundary lies in; across a border, the unit holding most of it wins and the straddle is audited; a county or payam that disagrees with the geometry is overridden and audited. Administrators see the units on the Admin units page |  | Done (sample Terekeka boundaries only; the gazetteer comes with B0.3) |
| B3.5 | Spatial conflict case workflow for the county surveyor: resolve, adjust, escalate to dispute | B3.2, B5.1 | Partial |
| B3.6 | Zoning layers and land-use plans with effective dates |  | Done |
| B3.7 | Protected layers: stock routes, water points, forests, shrines, with blocking rules. Each layer is `block` (the parcel is refused) or `escalate` (recorded in conflict and held for the PLC); stock routes, water points and grazing areas escalate by default, forests and shrines block. `protected-layers:import file.geojson` loads them; administrators and PLC members see the layers and open cases on the Protected layers page. See `docs/b3.7-protected-layers.md` |  | Done (sample Gemmaiza layers only; PLC resolution comes with B3.5 and B5.1) |
| B3.8 | Subdivision and amalgamation with parent and child folios | B3.3, B4.3 | To do |
| B3.9 | Map viewer (MapLibre) inside Inertia pages, with layers and parcel search. The app cuts the vector tiles itself from PostGIS (`/map/tiles/{layer}/{z}/{x}/{y}`), so no tile server is installed; Martin can serve the same URLs later. Parcels, admin units, zoning and protected layers can each be turned on or off; parcels are found by ID or place name in English or Arabic. MapLibre loads after the page has painted, so the page stays inside the 200 KB budget. See `docs/b3.9-map-viewer.md` | B3.4 | Done (hybrid, satellite or plain background; the Esri imagery licence must be confirmed before go-live) |
| B3.10 | Base imagery packaging for offline field use |  | To do |

### Phase 4: Parties and registry

Gate: a registrar opens a folio, registers a right and prints a QR-verifiable certificate.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B4.1 | Rights table with one live ownership-class right per parcel enforced in the database |  | Done (spike) |
| B4.2 | Parties: persons, groups, communities, companies, government bodies; identity evidence |  | Done (see [parties spec](parties.md)) |
| B4.3 | Folios (BA units) with rights and encumbrances in priority order | B4.1, B4.2 | Done (see [folios spec](folios-b4.3.md)) |
| B4.4 | Co-ownership: shares that sum to one, joint spouses (adjust the one-owner index to allow shares) | B4.1, B4.2 | Partial |
| B4.5 | Right types beyond ownership: lease, sublease, usufruct, easement, mortgage, caveat, with term validation | B4.3 | Done (see [right types spec](b4.5-right-types.md)) |
| B4.6 | Sporadic registration case (holder applies at the desk) | B5.1 | To do |
| B4.7 | Systematic registration campaigns: declared area, schedule, field teams, 30-day display | B5.1, B7.1 | To do |
| B4.8 | Title and customary certificate generation with QR verification | B4.3, B1.11 | Done (see [certificates spec](b4.8-certificates.md); upstream sync of certificates is left for B12.2) |
| B4.9 | Transfers: sale, gift, inheritance, with spouse and heir consent capture | B4.3, B5.1 | To do |
| B4.10 | Succession case for deceased owners | B4.9 | To do |
| B4.11 | Mortgage registration, discharge and bank lookup API | B4.5 | To do |
| B4.12 | Corrections with reason and second approver; title replacement for loss | B4.3 | To do |

### Phase 5: Case engine, consultation and notices

Gate: one case type runs end to end with deadlines, a consultation, a public notice and an objection.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B5.1 | Generic case model: type, steps, assignee, deadline, decision, decided\_by, reasons, rule set version | B1.6 | Done |
| B5.2 | Case type definitions as data, with step guards that call land-rules checks. `case_types` and `case_type_steps` hold each versioned type: steps in order, the roles that may close each, a deadline in days, and named guards. Five types are seeded: sporadic registration, transfer, allocation, spatial conflict and correction. The guard registry in the `land-rules` crate maps six names to checks: area threshold, no live owner, one live owner, two-person rule, no conflict declared, protected layers clear. A step closes only when its guards pass; each check records its outcomes and rule set version on the step, and a case keeps the type version it opened under. Administrators see the types on the Case types page. See `docs/b5.2-case-types.md` | B5.1 | Done (types are edited by migration; no editing screen yet) |
| B5.3 | Consultations: notice, attendance by gender and role, minutes, signatures or thumbprints, objections. Recording a notice starts the `consultation_notice` window (`period_consultation_notice_days`, 7 to start); the meeting is recorded after it with attendance by role, women and men apart; signatures or witnessed thumbprints follow; every objection gets an outcome before the record closes. The `consultation_held` guard needs a closed consultation, and allocation version 2 adds a consultation step that uses it. See `docs/b5.3-consultations.md` | B5.1 | Done (web forms; offline capture with B7.5) |
| B5.4 | Public notices on boards, radio, SMS and portal, with objection windows | B5.1 | To do |
| B5.5 | Objections open dispute cases and place a caveat | B5.4, B10.1 | To do |
| B5.6 | Deadline engine: statutory periods, reminders, escalation on breach. Eight statutory periods (windows and duties) take their length from the rule set; `deadlines:sweep` runs hourly to remind the holder, tell them when a window closes, alert holder and supervisors on a breach, and escalate a level up after `deadline_escalation_days`. Alerts are in-app at `/deadline-alerts`. See `docs/b5.6-deadline-engine.md` | B5.1 | Done (in-app alerts only; SMS with B5.4) |
| B5.7 | Statutory notice and letter templates (English and Arabic) with computed dates | B5.6 | To do |
| B5.8 | Officer work queues per jurisdiction and role. Each role assignment is a queue; `/work-queue` lists the open cases the officer holds, the proposed decisions awaiting their confirmation, and the unassigned cases whose current step their role may close, overdue first and then by the nearest step or statutory deadline. Declaring a conflict releases a held case back to colleagues. See `docs/b5.8-work-queues.md` | B5.1 | Done (no supervisor view of another officer's queue yet) |

### Phase 6: Customary and community land

Gate: a rural pilot community is mapped, enquired and issued a customary certificate.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B6.1 | Community land enquiry (s.59): members, trustees, competing claims, access, intended use | B4.2, B5.3 | To do |
| B6.2 | Group holders with trustees and leader-in-trust duties flagged on the folio | B4.2 | To do |
| B6.3 | Traditional Authority customary allocation with notice to CLA and PLC | B5.2 | To do |
| B6.4 | Cancellation of customary rights for breach or misuse, with appeal link | B5.2 | To do |
| B6.5 | Oral evidence: audio plus transcript, witness statements, weights | B1.11 | To do |
| B6.6 | Inter-community boundary recording and disputes | B3.4, B10.1 | To do |

### Phase 7: Field app

Gate: a field team completes a registration walk offline and syncs it over a bad link.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B7.1 | Tauri 2 shell on Android with SQLite/SpatiaLite and the shared crates | B2.1 | To do |
| B7.2 | Device key generation and enrolment flow | B2.2 | To do |
| B7.3 | Offline boundary capture: walk, sketch, imagery tracing, accuracy display | B3.3 | To do |
| B7.4 | Offline overlap and protected-layer checks on the device | B3.2, B3.7 | To do |
| B7.5 | Offline forms: applications, consultations, witness statements, inspections, census | B5.3 | To do |
| B7.6 | Photo, audio and thumbprint capture with hashing | B6.5 | To do |
| B7.7 | Sync screen: bundle status, last contact, USB export | B2.10 | To do |

### Phase 8: Allocation, leasing and revenue

Gate: an allocation runs with consultation, notice, threshold routing and payment, with no possible double grant.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B8.1 | Allocation application for public and community land with eligibility checks | B5.2 | To do |
| B8.2 | Area thresholds: ministry approval above 250 feddans (rule implemented, routing to do) |  | Partial |
| B8.3 | Land ceiling per party computed across parcels and states | B4.2, B8.1 | To do |
| B8.4 | Approval chains per body (TA, PLC, CLA, State Ministry, Investment Authority) | B5.2 | To do |
| B8.5 | Lease register: term up to 99 years, rent, conditions, sublease within head lease | B4.5 | To do |
| B8.6 | Community lease with reversion to the community at expiry | B8.5 | To do |
| B8.7 | Lease breach: arrears ageing, 90-day notice, 30-day remedy, court handover | B8.5, B5.6 | To do |
| B8.8 | Fee schedules, invoices and receipts tied to rule set versions | B1.10 | To do |
| B8.9 | Mobile money and bank payments with daily reconciliation | B8.8 | To do |
| B8.10 | Ground rent billing and statements | B8.5, B8.8 | To do |
| B8.11 | Property tax roll export | B8.10 | To do |

### Phase 9: Permitting, inspections and enforcement

Gate: a building permit is issued with conditions, inspected in the field and enforced on breach.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B9.1 | Permit applications: building, change of use, subdivision, land use | B5.2 | To do |
| B9.2 | Zoning compliance check and rezoning case | B3.6 | To do |
| B9.3 | Plan upload and review with comments and conditions | B9.1 | To do |
| B9.4 | Inspection scheduling, checklists and offline inspection capture | B7.5 | To do |
| B9.5 | Complaint intake: encroachment, illegal allocation, blocked grazing or water | B5.1 | To do |
| B9.6 | Enforcement actions with statutory notice periods and good-faith occupant flag | B9.5, B5.6 | To do |
| B9.7 | Pastoral obstruction offence cases (s.67, s.68) | B9.6 | To do |
| B9.8 | Eviction gate: no eviction without a court order reference | B9.6 | To do |

### Phase 10: Disputes, appeals and irregular allocations

Gate: a dispute moves from mediation to award, and the award is registered on the folio.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B10.1 | Dispute cases with stages: mediation, arbitration, Land Commission, Land Division | B5.1 | To do |
| B10.2 | Caveats placed automatically and blocking transfers while open | B4.5 | To do |
| B10.3 | Awards and court orders registered against the folio | B10.1 | To do |
| B10.4 | Appeal cases with one-year deadline and configurable route (s.51) | B10.1 | To do |
| B10.5 | Irregular allocation flag with discovery date and one-year countdown (s.90) | B10.1 | To do |
| B10.6 | Historical restitution claims register feeding disputes (s.78 to s.83) | B10.1 | To do |

### Phase 11: Investment, expropriation and compensation

Gate: an expropriation runs from plan to paid compensation, with transfer blocked until agreement.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B11.1 | Investor intake with the s.62 package and investment certificate | B8.1 | To do |
| B11.2 | ESIA upload, review and decision | B11.1 | To do |
| B11.3 | Community benefit agreement linked to consultation | B5.3 | To do |
| B11.4 | Compliance visits and termination case (s.65) | B9.4 | To do |
| B11.5 | Expropriation plan, gazette notice and hearing | B5.4 | To do |
| B11.6 | Affected-persons census on tablets | B7.5 | To do |
| B11.7 | Valuation by the Compensation Committee and agreement per affected party | B11.6 | To do |
| B11.8 | Transfer block until agreement; payment tracking; interest after 60 days | B11.7 | To do |
| B11.9 | Resettlement plans linked to households and payments (s.72) | B11.6 | To do |

### Phase 12: Public portal, transparency, oversight and go-live

Gate: three states live, monthly transparency report published, government team running operations.

| ID | Item | Depends on | Status |
| --- | --- | --- | --- |
| B12.1 | Public portal (Inertia SSR): applications, status tracking, notices, objections | B5.4 | To do |
| B12.2 | Title verification by QR and certificate number | B4.8 | To do |
| B12.3 | SMS and USSD status and notices through a local aggregator | B12.1 | To do |
| B12.4 | Monthly transparency statistics by county, class, gender, nationality | B8.1 | To do |
| B12.5 | Anomaly reports: unusual approval volumes, approvals faster than notice periods, repeat transfers | B1.9 | To do |
| B12.6 | Read-only oversight access for auditors and civil society | B1.6 | To do |
| B12.7 | Paper file digitisation workflow for files touched by a transaction | B4.3 | To do |
| B12.8 | Data migration from existing registries | B4.3 | To do |
| B12.9 | Security hardening, backups, encrypted off-site DR replica, restore drill |  | To do |
| B12.10 | Performance and bad-link testing at pilot scale | B2.8 | To do |
| B12.11 | Training materials and train-the-trainer for each role |  | To do |
| B12.12 | Operations handover: runbooks, monitoring, support desk |  | To do |

## Roles and permissions

Fifteen roles, each scoped to a jurisdiction; nobody approves what they proposed, and no role both allocates and registers. Roles follow the bodies the Act creates (s.42 to s.52) and the [Delivery Plan](https://claude.ai/artifact/7AArmSW5irakPRQJM36Doj)'s permission table.

| Code | Role | Scope | Can | Cannot |
| --- | --- | --- | --- | --- |
| CIT | Citizen or applicant (person, community rep, company) | Own cases | Apply, pay, track, object, verify a title, complain | See others' personal data |
| INV | Investor | Own files | Submit s.62 package, ESIA, track | Anything on community land without consultation |
| TA | Traditional Authority (chief) | Boma or community | Record customary allocations and cancellations, recommend community leases up to 250 feddans, mediate | Approve above 250 feddans; edit the registry |
| PLC | Payam Land Council clerk or member | Payam | Capture applications, demarcate, record consultations, decide payam allocations with Commissioner approval, mediate, arbitrate | Register titles |
| CLA | County Land Authority officer or member | County | Allocate public land with State approval, run consultations, recommend zoning, facilitate registration, arbitrate | Decide own or relatives' cases |
| SUR | Surveyor | County | Capture and upgrade geometry, resolve overlaps, subdivide | Change ownership |
| INS | Inspector or enforcement officer | County | Inspect, issue notices, capture evidence, open offence cases | Close a case without supervisor sign-off |
| REG | State registrar | State | Register rights and transfers, issue titles, place and lift caveats, correct records with a second approver | Allocate land |
| SMA | State Ministry approver | State | Approve allocations, leases, permits, zoning; co-approve above 250 feddans | Register titles |
| IA | Investment Authority officer | National or state | Review investor files and ESIA, co-approve large leases | Allocate community land alone |
| CC | Compensation Committee member | Per project | Value interests, record agreements, approve payments | Transfer land before agreement |
| LC | Land Commission officer | National, state branch | Decide appeals and compensation disputes, publish rule sets and fee schedules | Edit transaction history |
| CRT | Court liaison | State High Court, Land Division | Attach orders and awards to cases and folios | Anything else |
| AUD | Auditor or oversight observer | All, read only | Read the full audit trail, run anomaly reports | Any write |
| ADM | System administrator | National | Manage users, devices, rule set publication workflow | Write business records |

Controls that apply to every role: two-person rule on every rights-changing decision, conflict-of-interest declaration before deciding, device enrolment tied to an office, accounts disabled after 60 days dormant, quarterly access reviews signed by the board.

## User stories

58 stories across the 15 roles and field users, each with acceptance criteria a tester can check. Each story names the backlog items (B) that build it and the business rules (BR) it must obey.

### Citizen or applicant (CIT)

**US-CIT-01 Apply for land.** As a citizen, I want to apply for public or community land at a county desk, on the portal or through a payam clerk, so that I get land by the lawful route. (B8.1, B12.1; BR-ALC-01 to 09)

- The form asks for applicant, purpose, preferred area (in feddans and m2) and location, and shows the fee before submission.
- On submit I get a case number by SMS and on screen.
- If I am not a citizen, the form offers a lease only and never freehold (BR-PAR-02).
- Sex, ethnicity and religion are never used to accept or refuse the application (BR-GEN-06).

**US-CIT-02 Track my case.** As an applicant, I want to see my case's current step, who holds it and the next deadline, so that I know it is moving. (B5.1, B12.1, B12.3)

- Status is shown on the portal and by USSD using only my case number and a PIN.
- Each step change sends an SMS in English or Arabic.
- A step past its deadline shows as overdue to me and to the supervisor.

**US-CIT-03 Object to a notice.** As a neighbour or community member, I want to object to a registration, allocation or rezoning notice, so that land is not given away over my claim. (B5.4, B5.5)

- Objections are accepted only while the notice window is open, and the date of receipt is the authoritative tier's date.
- An accepted objection opens a dispute case and places a caveat on the parcel (BR-DSP-02).
- I receive the dispute case number.

**US-CIT-04 Verify a title.** As a buyer or bank, I want to scan a certificate's QR code or enter its number, so that I know it is genuine and current. (B12.2)

- The result shows valid, superseded or cancelled, the parcel ID, land class, right type and any caveat or mortgage flag.
- It shows no owner's personal details (BR-GEN-09).

**US-CIT-05 Report land grabbing.** As anyone, I want to report encroachment, an illegal allocation or a blocked stock route by SMS, USSD, portal or at a payam office, so that it is investigated. (B9.5)

- A report can be anonymous; a contact number is optional.
- Each report gets a reference and is routed to the inspector queue of the county where the location falls.

**US-CIT-06 Pay fees.** As an applicant, I want to pay by mobile money or bank and get a receipt, so that my case can proceed. (B8.8, B8.9)

- The amount comes from the fee schedule in force on the invoice date (BR-REV-01).
- A receipt number is issued for every payment; the step that needs the fee unlocks only once payment is reconciled (BR-REV-04).

**US-CIT-07 Register my existing land.** As a holder, I want to apply for sporadic registration of land I already hold, so that I get a title or customary certificate. (B4.6)

- I can attach documents, witness names and audio statements as evidence (BR-REG-11).
- The case cannot reach approval before the public display period ends (BR-REG-05).

### Investor (INV)

**US-INV-01 Submit an investment application.** As an investor, I want to submit the s.62 package online, so that my land request is reviewed. (B11.1; BR-INV-01)

- The submission is refused until every s.62 item is attached: activity, duration, investment certificate, nationality, area, financial and environmental guarantees.
- A foreign investor can request a lease only (BR-PAR-02).

**US-INV-02 Follow consultation and ESIA.** As an investor, I want to see consultation dates, ESIA review comments and conditions, so that I can respond on time. (B11.2, B11.3)

- Comments and conditions are visible to me; community objections are visible as counts and summaries.

### Traditional Authority (TA)

**US-TA-01 Record a customary allocation.** As a chief, I want to record an allocation of community land through my payam clerk or a tablet, so that it has legal force. (B6.3; BR-CUS-02 to 04)

- The record needs a consultation with attendance by gender and role.
- Saving it notifies the County Land Authority and Payam Land Council automatically.
- Above 250 feddans the case routes to the Ministry and I cannot approve it (BR-CUS-03).
- The holder's existing holdings are checked against the ceiling (BR-CUS-04).

**US-TA-02 Cancel a customary right.** As a chief, I want to cancel a right for breach or misuse, so that community land is protected. (B6.4; BR-CUS-05)

- Grounds and evidence are required; the holder is notified with the appeal route and deadline.
- The registry entry ends only after the appeal window passes or the appeal is decided.

**US-TA-03 Recommend a community lease.** As a chief, I want to recommend a lease of community land, so that the community benefits on agreed terms. (B8.6; BR-LSE-05, 06)

- Up to 250 feddans my recommendation plus CLA and PLC consultation is enough; above it the case goes to the Ministry and Investment Authority.
- The benefit terms and reversion date are recorded on the lease.

**US-TA-04 Mediate a dispute.** As a chief, I want to record a mediation and its outcome, so that agreed settlements are binding and visible. (B10.1; BR-DSP-01)

- Parties, witnesses, outcome and signatures or thumbprints are captured offline.
- If mediation fails, the case moves to arbitration with one action.

### Payam Land Council (PLC)

**US-PLC-01 Capture an application offline.** As a payam clerk, I want to capture applications and evidence on a tablet without a network, so that rural applicants need not travel. (B7.5)

- The record is signed by the device and queued in the outbox; it syncs when a link or USB courier is available.

**US-PLC-02 Demarcate a parcel.** As a PLC member, I want to walk the boundary with neighbours and record it, so that boundaries are agreed. (B7.3, B7.4)

- The tablet records survey method and accuracy, and warns on overlap or protected layers before saving.
- Neighbours' agreement is captured as signatures, thumbprints or audio.

**US-PLC-03 Record a consultation.** As a clerk, I want to record a community consultation, so that the approval step can close. (B5.3; BR-ALC-02)

- Date, place, attendance with women and youth counts, minutes and objections are required fields.

**US-PLC-04 Decide a payam allocation.** As a PLC member, I want to decide an allocation within my powers and send it for the Commissioner's approval, so that it follows s.50. (B8.4; BR-ALC-01)

- I cannot decide a case I proposed or where I declared a conflict (BR-GEN-03, 04).

**US-PLC-05 Protect grazing.** As a PLC member, I want applications overlapping stock routes or water points escalated to me, so that pastoral access is kept. (B3.7; BR-CAD-05)

### County Land Authority (CLA)

**US-CLA-01 Allocate public land.** As a CLA officer, I want to take an application through eligibility, consultation, notice and decision, then send it to the State for approval, so that allocations are lawful. (B8.1, B8.4)

- The decide button is disabled until a consultation exists and the notice window has closed with every objection resolved (BR-ALC-02, 03).
- The parcel must be free: no live owner, no open conflict, no caveat, no other office's lock (BR-ALC-06).
- A decision needs reasons; the rule set version is stored (BR-GEN-02).

**US-CLA-02 Work my queue.** As a CLA officer, I want a queue of cases in my county ordered by deadline, so that nothing lapses. (B5.8)

- Only my county's cases appear; overdue cases are on top.

**US-CLA-03 Recommend zoning.** As a CLA officer, I want to propose a zoning change on the map, so that the State can decide it. (B9.2; BR-PRM-01, 04)

- The proposal opens a rezoning case with consultation and public notice.

**US-CLA-04 Declare a conflict.** As an officer, I want to declare a conflict of interest on a case, so that someone else decides it. (B1.8)

- After a declaration the case leaves my queue and I can only read it.

**US-CLA-05 Arbitrate.** As a CLA member, I want to record an arbitration and award, so that it can be registered or appealed. (B10.1, B10.3)

### Surveyor (SUR)

**US-SUR-01 Resolve a spatial conflict.** As a surveyor, I want a queue of overlap cases with both polygons on the map, so that I can adjust, accept or escalate. (B3.5; BR-CAD-03, 04)

- Adjusting creates a new parcel version with reason; escalating opens a dispute.
- The conflicted parcel stays blocked from rights-changing transactions until resolved.

**US-SUR-02 Upgrade geometry.** As a surveyor, I want to replace a sketch or point with a GPS or precise survey, so that accuracy improves without losing history. (B3.3; BR-CAD-07)

**US-SUR-03 Subdivide or amalgamate.** As a surveyor, I want to split or merge parcels, so that transactions can proceed. (B3.8; BR-CAD-08)

- Child areas sum to the parent within tolerance; the registrar must approve before new folios open.

### Inspector or enforcement officer (INS)

**US-INS-01 Inspect offline.** As an inspector, I want scheduled inspections and checklists on my tablet, so that I can work without a network. (B9.4)

- Findings, photos and GPS track are captured and hashed; device time and server receipt time are both stored.

**US-INS-02 Issue a statutory notice.** As an inspector, I want the notice template and deadline computed for me, so that notices are lawful. (B9.6; BR-ENF-02)

- The notice period comes from the rule set for that offence; the notice can be printed or sent by SMS.

**US-INS-03 Escalate an obstruction offence.** As an inspector, I want to open an offence case when grazing or water access is blocked, so that it reaches the court. (B9.7; BR-ENF-05)

**US-INS-04 Request eviction.** As an enforcement officer, I want to record a court order before any eviction, so that evictions are lawful. (B9.8; BR-ENF-04)

- The eviction step cannot close without a court order reference and a copy.

### State registrar (REG)

**US-REG-01 Register a right.** As a registrar, I want to register an approved right on a folio, so that it has legal force. (B4.3, B2.6; BR-REG-01 to 03)

- Registration needs a parcel lock held by my office; it is consumed on success.
- A second live ownership right is refused unless it is a co-ownership share.

**US-REG-02 Issue a certificate.** As a registrar, I want to print a title or customary certificate with a QR code, so that it can be verified. (B4.8)

- The certificate lists encumbrances in priority order and can be reprinted only as a marked duplicate.

**US-REG-03 Register a transfer.** As a registrar, I want to register a sale, gift or inheritance, so that ownership changes are recorded. (B4.9; BR-REG-06 to 08)

- A caveat blocks it; spouse consent is required for married owners; a deceased owner needs a succession case.

**US-REG-04 Place or lift a caveat.** As a registrar, I want to place a caveat on dispute, court order or objection, and lift it only on the case's closure, so that land cannot move while contested. (B10.2)

**US-REG-05 Correct a record.** As a registrar, I want to correct an error with reason and a second approver, so that history stays intact. (B4.12; BR-GEN-01)

**US-REG-06 Run a systematic campaign.** As a registrar, I want to declare an area, schedule teams and run a 30-day display, so that whole areas are registered. (B4.7; BR-REG-05)

### State Ministry approver (SMA)

**US-SMA-01 Approve an allocation or lease.** As an approver, I want a decision screen with the map, consultation, notice result and rule checks, so that I approve on evidence. (B8.4)

- Every rule check shows pass or fail with its BR code; approve is disabled while any fails.
- I cannot approve a case I proposed.

**US-SMA-02 Approve over 250 feddans.** As an approver, I want large cases routed to me and the Investment Authority together, so that neither approves alone. (B8.2; BR-ALC-04)

**US-SMA-03 Decide zoning.** As an approver, I want to adopt a zoning plan with effective date, so that permits use it. (B3.6, B9.2)

**US-SMA-04 Approve a permit.** As an approver, I want to approve building or change-of-use permits with conditions, so that development follows the plan. (B9.1, B9.3)

### Investment Authority (IA)

**US-IA-01 Review an investor file.** As an IA officer, I want the s.62 checklist, ESIA and community agreement in one view, so that I can co-approve or refuse. (B11.1 to B11.3)

**US-IA-02 Monitor compliance.** As an IA officer, I want scheduled compliance visits and a termination case when terms are breached, so that idle concessions return. (B11.4; BR-INV-05)

### Compensation Committee (CC)

**US-CC-01 Value affected interests.** As a committee member, I want each affected person's interests listed from the census, so that each gets a valuation. (B11.6, B11.7; BR-EXP-03, 08)

**US-CC-02 Record agreement.** As a committee member, I want to record each affected party's agreement or refusal, so that transfer can proceed only where agreed. (B11.7, B11.8; BR-EXP-04)

**US-CC-03 Track payment and interest.** As a committee member, I want overdue payments to accrue interest automatically after 60 days, so that the law is applied. (B11.8; BR-EXP-05)

### Land Commission (LC)

**US-LC-01 Decide an appeal.** As a Commission officer, I want appeals with the full lower-forum record, so that I decide on evidence. (B10.4; BR-DSP-04)

**US-LC-02 Publish a rule set.** As a Commission officer, I want to publish a new rule set version with its effective date and gazette reference, so that ceilings, fees and periods change without code. (B1.10; BR-GEN-08)

- A new version needs a second approver and cannot take effect in the past.

**US-LC-03 Hear a compensation dispute.** As a Commission officer, I want refused compensation agreements routed to me, so that they are resolved. (BR-EXP-06)

### Court liaison (CRT)

**US-CRT-01 Attach a court order.** As court liaison, I want to attach orders and awards to cases and folios, so that they take effect in the register. (B10.3)

- Attaching a nullification order under s.90 ends the irregular right and lifts its locks.

### Auditor or oversight (AUD)

**US-AUD-01 Read the trail.** As an auditor, I want any record's full history with who, when, from which device and why, so that I can prove what happened. (B1.9; BR-AUD-01)

**US-AUD-02 See anomalies.** As an auditor, I want monthly anomaly reports, so that suspicious patterns are visible. (B12.5; BR-AUD-04)

**US-AUD-03 Verify integrity.** As an auditor, I want to run a hash-chain check on any tier, so that tampering is detected. (BR-AUD-02)

### System administrator (ADM)

**US-ADM-01 Manage users and roles.** As an admin, I want to assign roles with jurisdictions and see dormant accounts, so that access matches duties. (B1.6)

- I cannot assign myself a business role; dormant accounts are disabled automatically after 60 days.

**US-ADM-02 Enrol and revoke devices.** As an admin, I want to enrol a tablet to an office and revoke a lost one, so that only trusted devices sync. (B2.2, B2.7; BR-SYN-07, 09)

**US-ADM-03 Monitor sync.** As an admin, I want to see each device's and relay's last contact, lag and rejected events, so that I can fix sync problems. (B2.14)

**US-ADM-04 Restore a relay.** As an admin, I want to rebuild a lost county relay from the state hub's log, so that no work is lost. (B2.11)

### Field app user (any field role)

**US-FLD-01 Work a whole day offline.** As a field officer, I want every form and map to work with no network for days, so that I can work anywhere. (B7.1 to B7.7)

- Imagery and reference layers are pre-loaded; nothing blocks on the network except rights-changing approvals.

**US-FLD-02 Send by USB.** As a field officer, I want to export my outbox to an encrypted USB stick, so that records travel without a link. (B2.10)

## Business rules

119 rules in 15 modules; 13 are already enforced by the spike and 8 more are partly there. Type says where a rule's number comes from: **Law** is fixed by the Act, **Parameter** is set by regulation under s.101 and lives in a versioned rule set (the default shown is the starting value), and **Design** is a safeguard the system adds to make the law enforceable.

### General and integrity (GEN)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-GEN-01 | Records are never deleted. A correction is a new version with reason and a second approver. | s.90 | Design | To do |
| BR-GEN-02 | Every decision stores the deciding officer, reasons, date from the authoritative tier and the rule set version used. | s.90 | Design | To do |
| BR-GEN-03 | The officer who proposes a decision cannot approve it (two-person rule on every rights-changing decision). | s.90 | Design | To do |
| BR-GEN-04 | An officer must declare any conflict of interest before deciding; a declared or detected relationship to a party blocks them from the case. | s.90 | Design | To do |
| BR-GEN-05 | An officer acts only within their assigned jurisdiction (state, county, payam, boma). | s.43 to s.51 | Design | To do |
| BR-GEN-06 | No application, allocation or right may be refused on grounds of sex, ethnicity or religion; these fields never feed an eligibility rule. | s.13 | Law | To do |
| BR-GEN-07 | Decision and objection times are the authoritative tier's clock, not the device's; device time is kept as evidence. | s.57 | Design | To do |
| BR-GEN-08 | Ceilings, fees, notice periods and tolerances are versioned, dated rule parameters; a new version cannot take effect in the past. | s.101 | Law | Partial |
| BR-GEN-09 | Public channels show parcel status, notices and title validity, never owners' personal details, unless the board decides otherwise. | s.41 | Design | To do |
| BR-GEN-10 | Accounts dormant for 60 days are disabled. | none | Parameter | To do |

### Parties (PAR)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-PAR-01 | A party is a person, community, clan, family, association, company or government body. | s.11, s.58 | Law | Done |
| BR-PAR-02 | A non-citizen may hold land only by lease for a fixed term, never freehold or customary ownership. | s.14 | Law | Done (enforced when a right is registered to a recorded party, B4.3) |
| BR-PAR-03 | A community or group holder must have named trustees or members recorded before a right is registered to it. | s.11, s.58 | Law | Done (enforced when a right is registered to a recorded party, B4.3) |
| BR-PAR-04 | Women may own and inherit land; spouses can be joint owners on request. | s.13 | Law | To do |
| BR-PAR-05 | Identity is proven by national ID or, where none exists, by two witness statements recorded with the party. | s.39, s.81 | Design | Done |

### Cadastre and GIS (CAD)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-CAD-01 | Every parcel has exactly one land class: public, community or private. | s.9 to s.12 | Law | Done (spike) |
| BR-CAD-02 | A boundary must be a valid polygon (or a point for first registration) and record its survey method and accuracy. | s.53 | Design | Partial |
| BR-CAD-03 | A new boundary overlapping a live parcel by more than the tolerance is saved as in conflict and opens a conflict case; it is never silently merged. Default tolerance 5 m2. | s.53 | Parameter | Done (spike) |
| BR-CAD-04 | A parcel in conflict cannot take any rights-changing transaction until the conflict is resolved. | s.53 | Design | To do |
| BR-CAD-05 | An application overlapping a stock route, grazing area or water point is blocked or escalated to the PLC. | s.66 to s.68 | Law | Done (parcel records and resurveys) |
| BR-CAD-06 | Subterranean resources are never part of a parcel's rights. | s.6, s.60 | Law | To do |
| BR-CAD-07 | Geometry changes create a new parcel version with reason, method and accuracy; old versions stay. | s.57 | Design | Done |
| BR-CAD-08 | Child parcels of a subdivision cover the parent within the tolerance; the parent folio closes and child folios carry its encumbrances. | s.55 | Design | To do |
| BR-CAD-09 | Areas are stored in m2 and shown in feddans (1 feddan = 4,200.83 m2). | s.15 | Design | Done (spike) |

### Registry and rights (REG)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-REG-01 | A parcel holds at most one live ownership-class right (customary ownership or freehold), except co-ownership shares that sum to one. | s.53 | Law | Partial |
| BR-REG-02 | A rights-changing event is applied only if the recording office holds the parcel's lock; the lock is consumed on success. | s.53, s.60 | Design | Done (spike) |
| BR-REG-03 | Each parcel has one folio listing rights and encumbrances in priority order of registration. | s.55, s.57 | Law | Done (B4.3) |
| BR-REG-04 | Leases over two years must be registered to be enforceable against third parties. | s.56 | Law | To do |
| BR-REG-05 | First registration needs a public display period with objections before approval. Default 30 days. | s.53 to s.59 | Parameter | To do |
| BR-REG-06 | An open caveat blocks transfer, new grant, mortgage and subdivision of the parcel. | s.91 to s.99 | Design | Partial (B4.5: grants, mortgages, transfers and cancellations blocked; subdivision with B3.8) |
| BR-REG-07 | Transfer of land held by a married owner needs the spouse's recorded consent; heirs are captured on every transfer. | s.13 | Law | To do |
| BR-REG-08 | Land of a deceased owner moves only through a succession case. | s.13 | Law | To do |
| BR-REG-09 | Customary rights can be transferred only within the rules of the holding community; outside transfer needs the community's recorded consent. | s.8, s.11 | Law | To do |
| BR-REG-10 | Every certificate carries a QR code and number that resolve to its current status. | s.57 | Design | Done (B4.8) |
| BR-REG-11 | Evidence may be a title, community practice or oral testimony; oral evidence is stored as audio plus transcript. | s.39, s.81 | Law | To do |
| BR-REG-12 | Community land may be mortgaged only by a registered community. | s.35 to s.38 | Law | To do |

### Customary and community land (CUS)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-CUS-01 | Customary rights have the same legal force as statutory rights and are demarcated and registered. | s.8 | Law | To do |
| BR-CUS-02 | A Traditional Authority allocates customary land only after consultation, and the CLA and PLC are notified. | s.15 | Law | To do |
| BR-CUS-03 | An allocation above the threshold needs Ministry approval. Default 250 feddans. | s.15 | Parameter | Partial |
| BR-CUS-04 | A party's total holding may not exceed the land ceiling, counted across all parcels and states. | s.15(4) | Parameter | To do |
| BR-CUS-05 | Customary rights are cancelled only for breach or misuse, with grounds, notice to the holder, registry update and an appeal route. | s.16 | Law | To do |
| BR-CUS-06 | Community land is registered only after a community land enquiry records members, trustees, competing claims, access and intended use. | s.59 | Law | To do |
| BR-CUS-07 | Trustees' duties are shown on the folio of land held in trust. | s.58 | Law | To do |
| BR-CUS-08 | Inter-community boundaries are recorded by the State Ministry. | s.43 | Law | To do |

### Allocation (ALC)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-ALC-01 | The CLA allocates public land with State approval; the PLC allocates with the County Commissioner's approval. | s.46, s.50 | Law | To do |
| BR-ALC-02 | No allocation is approved without a consultation record (date, attendance by gender and role, minutes, objections). | s.41 | Law | Done (B5.3 guard on allocation v2) |
| BR-ALC-03 | No allocation is approved before its public notice window closes and every objection is resolved. Default window 30 days. | s.41 | Parameter | To do |
| BR-ALC-04 | Allocations and leases above the threshold go to the State Ministry and Investment Authority together. Default 250 feddans. | s.15, s.27 | Parameter | Partial |
| BR-ALC-05 | The applicant's total holding after allocation must be within the ceiling. | s.15(4) | Parameter | To do |
| BR-ALC-06 | The parcel must be free: no live ownership right, no open conflict, no caveat and no lock held by another office. | s.53, s.90 | Design | Partial |
| BR-ALC-07 | The intended use must be allowed by the zoning in force on the application date. | s.43 | Law | To do |
| BR-ALC-08 | Non-citizens are offered leases only. | s.14 | Law | To do |
| BR-ALC-09 | Every approved allocation appears in the monthly transparency statistics. | s.41 | Design | To do |

### Leases and other rights (LSE)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-LSE-01 | A lease term is at most 99 years. | s.18 to s.27 | Law | Done (B4.5) |
| BR-LSE-02 | A lease over one year must be in writing. | s.17 to s.21 | Law | To do |
| BR-LSE-03 | A sublease ends on or before the head lease's end date. | s.21 | Law | Done (B4.5) |
| BR-LSE-04 | After 90 days of rent arrears a notice issues giving up to 30 days to remedy before court action. | s.24 to s.26 | Law | To do |
| BR-LSE-05 | Community land leases up to the threshold need the TA's recommendation after CLA and PLC consultation; above it, Ministry and Investment Authority approval. | s.27 | Law | To do |
| BR-LSE-06 | A lease of community land reverts to the community at expiry, scheduled automatically. | s.27 | Law | To do |
| BR-LSE-07 | A lease is forfeited only by court order, never by an officer's decision. | s.24 to s.26 | Law | To do |
| BR-LSE-08 | Easements are created by contract and registered when written. | s.28 to s.30 | Law | To do |
| BR-LSE-09 | A usufruct lasts at most for the holder's life; a sublease of a usufruct is at most 3 years. | s.31 to s.34 | Law | Partial (B4.5: 3-year sublease; life limit not yet) |
| BR-LSE-10 | Mortgages are registered; priority follows registration order. | s.35 to s.38 | Law | To do |
| BR-LSE-11 | Lease expiry alerts go to the holder and registry before expiry. Default 12, 6 and 1 months. | none | Parameter | To do |

### Permits and zoning (PRM)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-PRM-01 | The State zones land; the CLA recommends zoning. | s.43, s.46 | Law | To do |
| BR-PRM-02 | Every permit application is checked against the zoning and land-use plan in force on its date. | s.43 | Law | To do |
| BR-PRM-03 | A permit applicant must hold a registered right on the parcel or the holder's recorded consent. | s.43 | Design | To do |
| BR-PRM-04 | A rezoning needs consultation and a public notice before the State decides. | s.41, s.43 | Law | To do |
| BR-PRM-05 | An approved permit generates its conditions and inspection milestones. | s.43 | Design | To do |
| BR-PRM-06 | A permit is not issued while any fee on the case is unpaid. | s.97 | Design | To do |
| BR-PRM-07 | A permit lapses if work has not started within its validity period. Default 24 months. | none | Parameter | To do |

### Inspections and enforcement (ENF)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-ENF-01 | Inspection evidence (photos, GPS track, checklist) is hashed on capture and stores both device and receipt time. | s.57 | Design | To do |
| BR-ENF-02 | Unauthorised occupants get the statutory notice before action: seven days for occupation after the Act, one month's written notice otherwise. | s.84 to s.89 | Law | To do |
| BR-ENF-03 | Good-faith occupants are flagged and handled under the Act's good-faith provisions. | s.84 to s.89 | Law | To do |
| BR-ENF-04 | No eviction proceeds without a court order reference and copy. | s.84 to s.89 | Law | To do |
| BR-ENF-05 | Obstructing grazing or water access is an offence (up to two years' imprisonment); the case is referred to court. | s.67, s.68 | Law | To do |
| BR-ENF-06 | An enforcement case closes only with supervisor sign-off. | none | Design | To do |
| BR-ENF-07 | An inspector cannot inspect a parcel where they or a relative hold an interest. | s.90 | Design | To do |

### Disputes and appeals (DSP)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-DSP-01 | Disputes go first to mediation or arbitration by the TA, PLC or CLA, then to the Land Commission, then to the Land Division of the State High Court. | s.91 to s.99 | Law | To do |
| BR-DSP-02 | Opening a dispute or accepting an objection places a caveat on the parcel until the case closes. | s.91 to s.99 | Design | To do |
| BR-DSP-03 | Awards and court orders are registered on the folio and change rights only through a registered event. | s.99 | Law | To do |
| BR-DSP-04 | Appeals must be lodged within one year; the route from the CLA is configurable until s.51 is clarified. | s.44 to s.51 | Parameter | To do |
| BR-DSP-05 | Restitution claims are recorded as disputes even though the s.78 window has closed. | s.78 to s.83 | Design | To do |
| BR-DSP-06 | An allocation made without following procedure is flagged irregular with its discovery date; it can be nullified by a court within one year of discovery. | s.90 | Law | To do |
| BR-DSP-07 | The person who allocated an irregular parcel is recorded for abuse-of-office referral. | s.90 | Law | To do |

### Investment (INV)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-INV-01 | An investment application is reviewed only when the s.62 package is complete. | s.62 | Law | To do |
| BR-INV-02 | Investment on community land needs community consultation and a recorded benefit agreement. | s.63 | Law | To do |
| BR-INV-03 | Social, economic and environmental impact assessment is reviewed before approval. | s.61 to s.65, s.70 | Law | To do |
| BR-INV-04 | Investment leases follow the same area threshold routing as other allocations. | s.27 | Parameter | To do |
| BR-INV-05 | Non-compliance with investment terms opens a termination case. | s.65 | Law | To do |
| BR-INV-06 | Foreign investors hold leases only. | s.14 | Law | To do |

### Expropriation and compensation (EXP)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-EXP-01 | Expropriation is only for public interest, with a plan stating the land, interest, purpose and reasons. | s.73 | Law | To do |
| BR-EXP-02 | Consultation and notice to owners and the public come before acquisition; large projects need a public hearing. | s.74 | Law | To do |
| BR-EXP-03 | The Compensation Committee values each affected interest. | s.76 | Law | To do |
| BR-EXP-04 | No transfer of an affected interest is registered before agreement on compensation. | s.75 | Law | To do |
| BR-EXP-05 | Interest accrues on compensation unpaid 60 days after it falls due. Rate from the rule set. | s.77 | Law and Parameter | To do |
| BR-EXP-06 | Compensation disputes go to the Land Commission. | s.76, s.96 | Law | To do |
| BR-EXP-07 | Displaced households are linked to a resettlement plan. | s.72 | Law | To do |
| BR-EXP-08 | Every affected interest is enumerated, including customary holders and occupiers without title. | s.8, s.75 | Law | To do |

### Revenue (REV)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-REV-01 | Fees are set by the Land Commission with Finance and charged from the schedule in force on the invoice date. | s.97, s.100 | Parameter | To do |
| BR-REV-02 | Every payment gets a receipt number; no case step accepts unreceipted cash. | s.97 | Design | To do |
| BR-REV-03 | Mobile money and bank payments are reconciled daily; unreconciled payments do not unlock steps. | none | Design | To do |
| BR-REV-04 | A step that requires a fee closes only when the fee is paid or waived by an authorised role with reasons. | s.97 | Design | To do |
| BR-REV-05 | Refunds and waivers need a second approver. | s.90 | Design | To do |
| BR-REV-06 | Ground rent is billed from the lease's rent schedule. | s.17 to s.26 | Law | To do |

### Audit and transparency (AUD)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-AUD-01 | Every write produces an audit event with before and after hash, user, device, office, time and signature. | s.90 | Design | Partial |
| BR-AUD-02 | Each tier verifies the hash chain on receipt; a break raises an incident and stops that chain. | s.57 | Design | Done (spike) |
| BR-AUD-03 | Oversight users have read access everywhere and write access nowhere. | s.90 | Design | To do |
| BR-AUD-04 | Anomaly flags: an officer's approval volume above the norm, approvals faster than the notice window, a parcel transferred more than twice in 12 months. | s.90 | Parameter | To do |
| BR-AUD-05 | A transparency report is published monthly: allocations by county, class, area, gender and nationality; disputes and caveats; investment leases; expropriations and compensation. | s.41 | Design | To do |

### Sync and offline (SYN)

| ID | Rule | Act | Type | Status |
| --- | --- | --- | --- | --- |
| BR-SYN-01 | Low-risk events (applications, surveys, consultations, inspections) are accepted offline. | none | Design | Done (spike) |
| BR-SYN-02 | Rights-changing events need a parcel lock from the authoritative tier. | s.53 | Design | Done (spike) |
| BR-SYN-03 | A lock expires after a set time and can then be taken by another office. Default 60 minutes. | none | Parameter | Done (spike) |
| BR-SYN-04 | A resent bundle is never applied twice. | none | Design | Done (spike) |
| BR-SYN-05 | A gap in a device's chain stops processing and asks the device to resend. | none | Design | Done (spike) |
| BR-SYN-06 | A tampered or wrongly signed envelope is refused. | s.57 | Design | Done (spike) |
| BR-SYN-07 | Bundles from unenrolled devices are refused. | none | Design | Done (spike) |
| BR-SYN-08 | A spatial conflict found at sync opens a conflict case and never overwrites. | s.53 | Design | Done (spike) |
| BR-SYN-09 | Events signed by a revoked device after its revocation time are refused. | none | Design | Done |

## Open questions

These need an answer from the Ministry, the Land Commission or the legal adviser before the rules they touch are frozen (backlog B0.2).

- [ ] Confirm every section reference in Business rules against the gazetted text of the Act; several here follow the Delivery Plan's provision map rather than a line-by-line reading.
- [ ] Which appeal route applies from the County Land Authority, given the inconsistency in s.51 (BR-DSP-04)?
- [ ] What is the land ceiling per holder under s.15(4), and is it per state or national (BR-CUS-04, BR-ALC-05)?
- [ ] Is the 30-day public display for first registration and allocation set by regulation, or should the Commission set it (BR-REG-05, BR-ALC-03)?
- [ ] How should transfers of customary rights outside the community be handled: barred, or allowed with community consent (BR-REG-09)?
- [ ] Which interest rate applies to late compensation under s.77 (BR-EXP-05)?
- [ ] Should co-ownership by spouses be the default or opt-in at registration (BR-PAR-04)?
- [ ] Will the s.101 regulation recognise device signatures and QR certificates as legal evidence (B0.1)?
- [ ] Who may see owners' names on the public portal, if anyone (BR-GEN-09)?
- [ ] Assumption to confirm: permit validity of 24 months and lease expiry alerts at 12, 6 and 1 months are starting values only (BR-PRM-07, BR-LSE-11).

## Sources

- [Land Act, 2009 (FAOLEX PDF)](https://faolex.fao.org/docs/pdf/ssd181072.pdf)
- [South Sudan State Land Management and Permitting System: Delivery Plan](https://claude.ai/artifact/7AArmSW5irakPRQJM36Doj)
- Spike code in the project's `slims-spike` folder: crates `ladm-domain`, `land-rules`, `signing`, `sync-core`; migrations for parcels, rights, spatial conflicts, devices, sync outbox and inbox, parcel locks; tests for parcels, locks and bundles.
