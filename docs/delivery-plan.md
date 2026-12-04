# South Sudan State Land Management & Permitting System: Delivery Plan

Dec 4, 2026 · @Morlex

## Executive summary

Build a State Land Information and Permitting System (working name **SLIMS**) that makes every land decision under the [Land Act, 2009](https://faolex.fao.org/docs/pdf/ssd181072.pdf) a recorded, map-referenced, consulted and appealable transaction. Deliver it in four phases over about 36 months, starting with one state pilot in month 7, at an estimated **USD 6 to 12 million** for build plus a three-state rollout.

The system has three jobs, taken from the brief:

- **Fairer distribution.** Every allocation of public, community or leasehold land goes through a single queue with published criteria, ceilings (250 feddans before ministry approval, s.15 and s.27) and a public notice period. Allocation statistics by county, gender and applicant type are published.
- **Stopping land grabbing.** No parcel can be allocated, leased or transferred twice: the cadastre enforces one live owner per parcel, overlapping polygons block approval, and every decision carries the identity of who made it. Irregular allocations (s.90) and abuse of office become visible and reportable.
- **A lawful path to acquire land.** Citizens, communities and investors see one published route per land type, with the legal steps, fees and timelines of the Act built into the workflow, so the lawful route is also the easiest one.

The architecture reuses the offline-first, store-and-forward pattern from the civil birth registry: county offices and Payam field teams work fully offline on tablets and laptops, a county relay holds a signed outbox, and sync to the state and national registry happens whenever a link exists. The stack is Laravel Rust (a full-stack Rust framework that compiles to a single binary) with Inertia.js, React, shadcn/ui and Tailwind, and the same Rust crates power the sync engine and the offline field app. Municipal permitting tools (GeoCivix, OpenGov, CitizenServe, CivicPlus) supply the pattern for zoning, building permits, inspections and enforcement, but the core of SLIMS is a land registry and customary-rights recorder those products do not offer.

Two things gate success more than software: a gazetted regulation under s.101 that makes the electronic register legally authoritative, and a governance board that includes Traditional Authorities, women's representatives and civil society from day one.

## The legal foundation

The [Land Act, 2009](https://faolex.fao.org/en/documents/LEX-FAOC181072/land-act-2009-ssd-2009) remains the governing land statute, and the system must implement it as written. The [draft National Land Policy](https://www.eyeradio.org/land-minister-tables-draft-national-land-policy-2023-in-parliament/) was tabled in the National Legislative Assembly in November 2024 and is not yet law, so SLIMS keeps policy-driven rules (ceilings, fees, timelines) in configuration, not code.

**What the Act establishes**

- **All land belongs to the people**; government regulates its use (s.7). Subterranean resources belong to the national government (s.6, s.60).
- **Three tenure systems**: customary, freehold and leasehold (s.7). Customary rights have equal legal force with statutory rights and must be demarcated and registered (s.8).
- **Three land classes**: public land held in trust by government (s.10), community land held by communities defined by ethnicity, residence or interest (s.11), and private land held as freehold or leasehold (s.12).
- **Equal rights**: no denial on grounds of sex, ethnicity or religion; women may own and inherit land (s.13). Foreigners may hold leases but never freehold (s.14).
- **Derivative rights**: leases up to 99 years (s.18–27), easements (s.28–30), usufruct (s.31–34) and mortgages (s.35–38). Leases over two years must be registered (s.56).
- **Expropriation** only for public interest, after consultation and notice, with just compensation; no transfer before agreement, and interest after 60 days' late payment (s.73–77).
- **Investment land** requires community consultation, an investment certificate, guarantees, and social, economic and environmental impact assessment (s.61–65, s.70).
- **Pastoral land and water access** are protected; obstruction is an offence carrying up to two years' imprisonment (s.66–68).
- **Irregular allocations** made without following procedure can be nullified by a court within one year of discovery, and abuse of office is punishable (s.90). This is the Act's direct anti-land-grabbing clause.
- **Disputes** go first to mediation and arbitration by Traditional Authorities, Payam Land Councils or County Land Authorities, then to the Land Commission and the Land Division of each State High Court (s.91–99).

**Institutions the system serves**

| Body | Section | Role the system supports |
| --- | --- | --- |
| Ministry of Lands (national) | s.42, s.54 | Policy, national cadastre, systematic registration, central Land Registry |
| State Ministry | s.43 | State land, leases, survey office, zoning, state register, inter-community boundaries |
| Land Commission | s.52, s.79, s.96, s.100–101 | Regulations, fees, arbitration appeals, compensation disputes, restitution |
| County Land Authority | s.44–47 | Allocates public land with State approval, recommends zoning, facilitates registration, chairs consultations |
| Payam Land Council | s.48–51 | Allocates public land with Commissioner approval, demarcation, protects grazing and customary rights, resolves disputes |
| Traditional Authority | s.15–16, s.27, s.92–94 | Allocates and cancels customary rights, recommends community leases, mediates and arbitrates |
| Investment Authority | s.27, s.61 | Co-approves large leases, holds the investment Land Use Plan |
| Compensation Committee | s.76 | Values and agrees compensation for expropriation |
| State High Court, Land Division | s.99 | Land cases, registration of awards, evictions |

**Gaps the plan must handle.** Section 51 is internally inconsistent on the appeal route from the County Land Authority, so the appeal path must be configurable until clarified by regulation. The s.78 restitution window (three years from commencement) has closed in law, but historical claims still arrive in practice, so the system records them as disputes rather than rejecting them. The Act names no electronic register: a regulation under s.101 is needed to make digital records and e-signatures legally authoritative.

## Provision-to-feature map

Every legal rule below becomes a configured workflow step, validation or record, so an officer cannot skip it and an auditor can prove it happened.

| Act provision | What the law requires | System feature |
| --- | --- | --- |
| s.7, s.9–12 Tenure and classes | Customary, freehold, leasehold; public, community, private land | Every parcel carries a `land_class` and every right a `tenure_type`; allowed transactions depend on both (no freehold to foreigners, no sale of customary rights) |
| s.8 Customary rights equal to statutory | Customary rights demarcated and registered | Customary Rights Recorder: community mapping, witness statements, sketch or GPS boundary, certificate of customary ownership |
| s.11, s.58–59 Community land | Community, clan, family, association or leader-in-trust holders; enquiry before registration | Group-holder records with named trustees and members; Community Land Enquiry workflow capturing competing claims, access, intended use; trustee duties flagged on title |
| s.13 Equal rights, women's inheritance | No discrimination; women may own and inherit | Co-ownership by default for spouses on request; mandatory spouse/heir capture on transfers and succession; gender-disaggregated allocation dashboards |
| s.14 Foreign holders | Lease only, fixed term | Applicant nationality check; freehold option blocked for non-citizens; lease term required |
| s.15 Customary allocation | Traditional Authority allocates after consultation, notifies CLA/PLC; above 250 feddans needs ministry approval; land ceiling by regulation | Allocation workflow with consultation record, automatic notice to county and payam, area threshold rule routing to ministry, configurable ceiling per holder |
| s.16 Cancellation of customary rights | Cancel for breach or misuse, notify registry | Cancellation case with grounds, evidence, notice to holder, registry update, appeal link |
| s.17–21 Leases and subleases | Up to 99 years; written if over 1 year; sublease within remaining term | Lease register with start, term, rent, conditions; sublease term validated against head lease; expiry alerts |
| s.24–26 Lease breach | 90-day arrears notice, up to 30-day remedy; breach notices; court route | Rent ledger, arrears ageing, auto-drafted statutory notices with remedy dates, case handover to mediation or court |
| s.27 Leases on community land | TA recommends up to 250 feddans after CLA/PLC consultation; larger needs Ministry plus Investment Authority; reverts to community on expiry | Community lease workflow with threshold routing, community benefit terms, reversion scheduled automatically at expiry |
| s.28–34 Easements and usufruct | Contract, registration if written; usufruct limited to life; sub-leases of usufruct max 3 years | Encumbrance records on the title schedule; term validation rules |
| s.35–38 Mortgages | Registered; community land may be mortgaged by registered communities | Charge registration with priority order on the encumbrance schedule; bank lookup API |
| s.39, s.81 Evidence | Title, or community practice; oral evidence admissible | Evidence model accepting documents, witness statements, audio recordings and photos, each with a weight and source |
| s.41 Consultation and transparency | Communities consulted before decisions | Consultation module: notice, meeting record, attendance (with women and youth counts), minutes, signatures or thumbprints, objections log |
| s.43, s.46 Zoning and planning | States zone; CLA recommends zoning | Zoning layers and land use plans in GIS; zoning check on every application; rezoning workflow |
| s.44–51 CLA, PLC, appeals | Allocation with approvals; appeals within one year | Role-based approval chains per body; appeal case with one-year deadline; configurable appeal route (s.51 ambiguity) |
| s.53–57 Registration | Systematic and sporadic registration; folio per parcel; certificate with encumbrances in priority order | Land Registry module: folio, parcel plan, title certificate with QR verification, transfer instruments, systematic registration area campaigns |
| s.61–65, s.70 Investment | Application contents, community consultation, impact assessment, compensation, termination for non-compliance | Investor portal: checklist of required documents (s.62), ESIA upload and review, community agreement, compliance monitoring visits, termination case |
| s.66–68 Pastoral land | Grazing areas and water access protected; obstruction is an offence | Protected layers (stock routes, water points); applications overlapping them blocked or escalated; offence reports to enforcement |
| s.71–72 Degradation, resettlement | Restoration, resettlement plans | Resettlement plan register linked to affected households and payments |
| s.73–77 Expropriation | Consultation, hearing, notice, Compensation Committee, no transfer before agreement, interest after 60 days | Expropriation workflow with gazette notice, affected-persons census, valuation, agreement record; transfer locked until agreement; interest calculator on overdue payments |
| s.78–83 Restitution | Claims for war displacement; compensation where restitution impossible | Historical claims register feeding the dispute module |
| s.84–89 Unauthorized occupancy | Notice periods (7 days post-Act, one month written), court order, good-faith occupants | Enforcement cases with statutory notice templates and dates; good-faith flag; eviction cannot proceed without a court order reference |
| s.90 Irregular allocations | Nullification within one year of discovery; abuse of office punishable | Irregularity flag, discovery date and one-year countdown, officer accountability trail, referral to court |
| s.91–99 Disputes | Mediation, arbitration, Land Commission appeal, Land Division | Dispute case management with stage tracking; caveat placed on parcel during dispute; awards registered against the folio |
| s.97, s.100 Fees | Commission sets fees with Finance | Fee schedule tables, receipts, mobile money and bank reconciliation |
| s.101 Regulations | Commission issues rules | Rules engine with versioned, dated parameters so a new regulation changes configuration, not code |

## Reference products and what to borrow

The municipal tools solve permitting, inspections and enforcement well, but all assume a complete parcel base and reliable internet, which South Sudan lacks. Borrow their workflow patterns; do not buy them as the core.

| Product | Strong at | Borrow for SLIMS | Why not adopt as the core |
| --- | --- | --- | --- |
| [GeoCivix](https://geocivix.com/land-management-software/) | GIS-centred permitting, zoning and rezoning, plan review, mobile inspections with offline capability | Map-first application intake; zoning check on every application; offline inspector app | US-hosted SaaS tied to ArcGIS; no customary tenure or title registry |
| OpenGov Permitting & Licensing | Configurable workflow builder, citizen portal, payment and status tracking | No-code workflow designer for each Act procedure; applicant status tracker | Cloud-only, needs constant connectivity; licensing cost per seat |
| CitizenServe | All-in-one permits, licensing, code enforcement, complaint intake | Complaint-to-case enforcement flow; fee schedules and receipts | No land registry or cadastral model |
| CivicPlus Community Development | Planning, permitting, inspections, code enforcement for small governments | Inspection checklists; violation notices with deadlines | Same gaps: no tenure, no offline-first sync |
| FAO SOLA / Open Tenure and GLTN STDM (open source) | Registry and community-based tenure recording | Customary-rights crowd-sourcing pattern; LADM data model | Smaller ecosystem; would need hardening and Arabic/English UI |

**Standards to adopt:** ISO 19152 Land Administration Domain Model (LADM) for the data model, the FAO Voluntary Guidelines on the Responsible Governance of Tenure (VGGT) for safeguards, and Fit-for-Purpose Land Administration for survey accuracy (handheld GPS and imagery first, precise survey only where value justifies it).

**Recommendation:** build a custom core on [Laravel Rust](https://laravel.com/rust/docs/structure) with Inertia.js, React, shadcn/ui and Tailwind, on PostgreSQL/PostGIS with LADM as the schema. Port the birth registry's store-and-forward design into Rust crates shared by the server and the field app. Keep an open-source GIS stack (QGIS, Martin, MapLibre) so the state owns its data without per-seat licences.

## Scope and modules

SLIMS covers ten modules, delivered in the order the law depends on them: you cannot allocate or permit without a parcel and a right to attach it to.

| # | Module | Covers | Phase |
| --- | --- | --- | --- |
| 1 | Cadastre and GIS | Parcel polygons, survey records, imagery base maps, zoning and protected layers (grazing, water, forests, shrines), overlap detection | 1 |
| 2 | Rights and Registry | Folios, owners, LADM rights, restrictions and responsibilities, title certificates with QR verification, transfers, succession, encumbrances | 1 |
| 3 | Customary and Community Land Recorder | Community mapping, group holders, Traditional Authority allocations and cancellations, community land enquiry (s.59) | 1 |
| 4 | Allocation and Leasing | Applications for public and community land, eligibility and ceiling rules, consultation records, threshold routing, leases, rent ledger | 2 |
| 5 | Development Permitting | Building, change-of-use, subdivision and land-use permits; zoning compliance checks; plan upload and review (the GeoCivix/OpenGov pattern) | 2 |
| 6 | Inspections and Enforcement | Mobile inspections, encroachment and illegal-allocation complaints, notices with statutory periods, pastoral-obstruction offences, court referrals | 2 |
| 7 | Disputes and Appeals | Mediation, arbitration, appeals, caveats on parcels, award registration | 2 |
| 8 | Investment, Expropriation and Compensation | Investor intake (s.62), ESIA, community agreements, expropriation notices, affected-persons census, valuation, payments, resettlement | 3 |
| 9 | Public Portal and Transparency | Status tracking by SMS and USSD, public notices, objection filing, title verification, allocation statistics | 2–3 |
| 10 | Revenue | Fee schedules, ground rent, receipts, mobile money and bank reconciliation, property tax roll export | 2 |

**Out of scope for the first 36 months:** a full national geodetic network, valuation for property tax beyond a roll export, digitising every historical paper file (only files touched by a transaction or a registration campaign are digitised), and integration with courts beyond case-reference exchange.

## Data model

The model follows ISO 19152 (LADM): a **party** holds a **right, restriction or responsibility (RRR)** over a **spatial unit**, backed by **source documents**. Every record carries a globally unique ID generated offline, the originating device and office, and a hash chain so tampering is detectable.

| Entity | Key fields | Notes |
| --- | --- | --- |
| Party | party\_id, type (person, community, clan, family, association, company, government body), names, national ID or witness-verified identity, gender, nationality, photo, biometric template (optional) | Communities link to member and trustee parties |
| Group membership | group\_party\_id, member\_party\_id, role (trustee, member, heir), share | Implements s.58 leader-in-trust and family holdings |
| Spatial unit (parcel) | parcel\_id, geometry (PostGIS polygon or point), area\_feddans, survey\_method, accuracy\_m, admin units (state, county, payam, boma) | Point or sketch allowed first, upgraded later (fit for purpose) |
| Land classification | parcel\_id, land\_class (public, community, private), zone, protected\_layers | Drives which workflows are allowed |
| Right (RRR) | rrr\_id, type (customary ownership, freehold, lease, sublease, usufruct, easement, mortgage, caveat), party, parcel, share, start, end, conditions, status | One live ownership-class right per parcel is enforced in the database |
| Folio (BA unit) | folio\_no, parcel, rights in priority order, parent folio | Mirrors s.55 and s.57 |
| Source document | doc\_id, type (application, consultation minutes, witness statement, audio, survey plan, approval, court order, gazette), hash, file, captured\_by | Oral evidence stored as audio plus transcript (s.81) |
| Application / Case | case\_id, workflow\_type, parcel(s), applicant, current\_step, due\_date, assigned\_body, decision, decided\_by, reasons | Every workflow is a case; decisions need named officer and reasons |
| Consultation | consultation\_id, case, date, location, attendees by gender and role, minutes, objections, signatures or thumbprints | Required before allocation, leasing, investment and expropriation |
| Public notice | notice\_id, case, channel (radio, notice board, SMS, portal), start, end, objections received | Objection window must close before approval |
| Inspection | inspection\_id, case or parcel, inspector, GPS track, photos, checklist, findings | Collected offline |
| Enforcement action | action\_id, parcel, offence (encroachment, s.67 obstruction, s.90 irregular allocation), notice type, deadline, court ref | Statutory notice periods computed |
| Dispute | dispute\_id, parcels, parties, stage (mediation, arbitration, Commission, court), forum, award, caveat\_id | Caveat blocks transfers while open |
| Payment | payment\_id, case, fee\_code, amount, channel, receipt\_no, reconciled | Fee schedule versioned by regulation |
| Audit event | event\_id, entity, action, before/after hash, user, device, office, time, signature | Append-only, replicated to national level |

**Integrity rules enforced at database and sync level**

- A parcel cannot hold two live ownership-class rights unless they are shares of one co-ownership.
- A new polygon overlapping an existing live parcel by more than a set tolerance opens a conflict case instead of saving silently.
- A right on community land cannot be created without a linked consultation record and, above 250 feddans, a ministry approval document.
- Records are never deleted. Corrections create a new version with a reason and approver.

## Roles and permissions

Permissions follow the Act's bodies and their geography: an officer acts only within their county, payam or boma, and no one can both propose and approve the same decision.

| Role | Where | Can do | Cannot do |
| --- | --- | --- | --- |
| Citizen / applicant | Portal, SMS, USSD, county desk | Apply, pay, track, object to notices, verify a title, file a complaint | See others' personal data |
| Traditional Authority (chief) | Boma, via payam clerk or tablet | Record customary allocations and cancellations, recommend community leases, mediate | Approve above 250 feddans; edit registry |
| Payam Land Council clerk and members | Payam | Capture applications, demarcate, record consultations, decide payam-level allocations with Commissioner approval, mediate and arbitrate | Register titles |
| County Land Authority officer and members | County office | Allocate public land with State approval, run consultations, recommend zoning, facilitate registration, arbitrate | Approve their own applications or relatives' (conflict declaration enforced) |
| Surveyor | Field and county | Capture and upgrade parcel geometry, resolve overlaps | Change ownership |
| Inspector / enforcement officer | Field | Inspections, notices, evidence capture | Close a case without supervisor sign-off |
| State registrar | State Ministry | Register rights and transfers, issue titles, place caveats | Allocate land |
| State Ministry approver | State | Approve allocations, leases and zoning; approve >250 feddans with Investment Authority | Register titles |
| Investment Authority officer | National / state | Review investor files and ESIA, co-approve large leases | Allocate community land alone |
| Compensation Committee member | Per project | Valuation, agreement, payment approval | Transfer land before agreement |
| Land Commission officer | National, state branches | Appeals, compensation disputes, fee schedules, regulation parameters | Edit transaction history |
| Court liaison | State High Court Land Division | Attach orders and awards to cases and folios | Anything else |
| Auditor / oversight (Auditor General, Anti-Corruption Commission, civil society observer) | Read-only, all levels | Full audit trail, anomaly reports | Any write |
| System administrator | National data centre | Users, devices, configuration | Business records (no write access to rights) |

**Controls:** two-person rule on every rights-changing decision; mandatory conflict-of-interest declaration; device enrollment tied to an office; dormant accounts disabled after 60 days; quarterly access reviews signed by the governance board.

## Core workflows

Six workflows carry most of the law. Each one is a configured case type with statutory steps, deadlines and approvers; the allocation flow is drawn below.

**1. Registering an existing right (systematic or sporadic, s.8, s.53–59)**

1. State declares a systematic registration area, or a holder applies at the county desk.
2. Public awareness by radio and chiefs; boma meetings announce dates.
3. Field team (surveyor, payam clerk, chief's representative) walks boundaries with neighbours and captures GPS polygon, photos, witness statements and audio.
4. For community land, the Community Land Enquiry records members, trustees, competing claims and intended use (s.59).
5. Overlap and protected-layer checks run on the device and again at the county relay.
6. A 30-day public display (notice board, radio, SMS) invites objections; objections open dispute cases and place a caveat.
7. Registrar approves; folio opens; certificate of title or certificate of customary ownership is printed with a QR code.

**2. Allocation of public or community land (s.15, s.27, s.46, s.50)** — drawn below.

&#91;embedded content: allocation of public or community land · 8 steps, 2 decisions\]

Objections freeze the parcel until resolved, and anything over 250 feddans goes to the Ministry and Investment Authority (s.15, s.27); every route ends in a parcel lock before registration.

**3. Lease and permit (s.17–27, s.43)**

1. Applicant with a registered right applies for a lease, change of use or building permit.
2. Zoning and land-use check against GIS layers; permit conditions generated.
3. Plans and documents reviewed; fee assessed and paid by mobile money or bank.
4. Lease or permit registered on the folio; rent schedule and inspection milestones created.
5. Inspections at milestones; non-compliance triggers notices under s.24–26.

**4. Investment acquisition (s.61–65, s.70)**

1. Investor submits the s.62 package: activity, duration, investment certificate, nationality, area, financial and environmental guarantees.
2. Site identified against the Land Use Plan; community notified.
3. ESIA submitted and reviewed; community consultation held and its benefit agreement recorded.
4. Threshold routing: up to 250 feddans by Traditional Authority recommendation with CLA and PLC; above it, Ministry plus Investment Authority.
5. Lease registered with reversion to community at expiry; compliance visits scheduled; termination case available to the Governor (s.65).

**5. Expropriation for public interest (s.73–77)**

1. Acquiring body files the plan: land, interest, purpose, reasons.
2. Consultation and, for large projects, public hearing; notice to owners and public.
3. Affected-persons census captured on tablets; Compensation Committee values each interest.
4. Agreement recorded per affected party. The system blocks transfer until agreement exists (s.75).
5. Payments tracked; interest added automatically after 60 days' delay; disputes go to the Land Commission.
6. Resettlement plan linked to affected households (s.72).

**6. Complaint, enforcement and dispute (s.67–68, s.84–99)**

1. Anyone reports encroachment, illegal allocation or blocked grazing by SMS, USSD, portal or at a payam office.
2. Inspector visits, captures evidence offline, and the case is classified.
3. Statutory notices issued with computed deadlines (seven days post-Act occupant, one month written notice).
4. Disputes go to mediation, then arbitration, then Land Commission appeal or the Land Division. A caveat freezes the parcel throughout.
5. Court orders and awards are attached to the folio; irregular allocations are referred under s.90 within one year of discovery.

## Architecture for low connectivity

Use the same four-tier store-and-forward design as the civil birth registry: work never waits for the network, and the national registry is the single source of truth once records arrive.

**Tiers**

- **Field devices (boma and payam).** Android tablets running a Tauri 2 app. Its Rust core reuses the domain, validation, signing and sync crates from the server, stores data in SQLite/SpatiaLite, and its UI reuses the React and shadcn/ui components from `resources/js`. Each device holds an enrolled key pair and signs every record.
- **County relay.** A ruggedised mini-server per county office (solar plus battery) running the Laravel Rust binary under systemd, PostgreSQL/PostGIS with the county's parcels, a queue worker and the scheduler. The sync agent runs as queued jobs and scheduled commands inside the same binary. Officers use the Inertia app over the office LAN with no internet.
- **State hub.** The same binary in state mode, selected by config: state registry, approvals, title printing, state GIS, and the parcel-lock service.
- **National registry and DR site.** The same binary in national mode: authoritative LADM database, public portal with Inertia server-side rendering, SMS/USSD gateway, mobile money integration, analytics. Hosted in a government data centre in Juba, with an encrypted off-site replica.

**Sync rules that matter for land**

- Records travel as signed, hash-chained event bundles (append-only), not row updates. Bundles can also move on encrypted USB when no link exists, the same courier fallback the birth registry uses.
- Low-risk events (applications, inspections, consultations) are accepted offline. **Rights-changing events (title, allocation approval, transfer) need a reservation from the authoritative tier**: the parcel is locked at the state hub before approval, so two offices cannot allocate the same land while disconnected.
- Spatial conflicts found at sync do not overwrite. They open a conflict case for the county surveyor.
- Each tier keeps a replay log, so a lost relay can be rebuilt from the state hub.

**Technology choices**

| Layer | Choice | Reason |
| --- | --- | --- |
| Framework | [Laravel Rust](https://laravel.com/rust/docs/structure): routing, handlers, models, migrations, queues, scheduler, events, policies, auth, broadcasting, feature flags | Your chosen stack; one compiled binary per tier, with migrations built in, is easy to ship to low-power county servers |
| Code layout | Cargo workspace: the `app` crate (Laravel Rust) plus shared crates `ladm-domain`, `land-rules`, `sync-core` and `signing`, used by both the server and the field app | One implementation of the Act's rules everywhere, online and offline |
| Web UI | Inertia.js with React (`.tsx` pages in `resources/js/pages`), shadcn/ui and Tailwind, built by Vite; SSR only for the public portal | No separate API layer for officers; SSR keeps the portal light on slow links |
| Database | PostgreSQL + PostGIS (`database-postgres` feature); SQLite/SpatiaLite on tablets | Laravel Rust's query builder covers ordinary tables; spatial queries go through its `db::query!` macro or the re-exported SQLx, wrapped in a small PostGIS module |
| Maps | MapLibre GL JS in React; Martin (a Rust vector-tile server) over PostGIS; QGIS for surveyors | No per-seat licences; vector tiles are small enough for weak links |
| Sync engine | `sync-core` crate: signed, hash-chained event bundles, outbox and inbox tables, USB courier export, parcel-lock client; driven by queued jobs and scheduled commands | Lives inside the same binary, so no extra service to run on each relay |
| Field app | Tauri 2 (Rust core, React and shadcn/ui front end) on Android | Inertia needs a live server, so the field app is Tauri; it shares crates and components with the server |
| Rules and permissions | Laravel Rust policies and auth guard; versioned rule tables for ceilings, fees and deadlines; feature flags to switch on modules per state | Regulation changes become data, not code |
| Documents | Laravel Rust filesystem with an S3-compatible disk (`s3` feature) pointed at MinIO; hashes stored in the registry | Tamper evidence; works on-premises |
| Access channels | Inertia web app, Tauri field app, USSD and SMS through a local aggregator, county walk-in desk | Most citizens use feature phones |
| Testing | `cargo test` with the framework's database refresh; sync tests replaying bundles across simulated relays | Sync correctness is the highest risk |

**Points to watch with Laravel Rust.** The framework's documentation shows it at version 0.x, so pin versions, budget for upgrades, and keep the shared crates free of framework types so they survive changes. The database docs do not mention spatial types, so the team writes a thin PostGIS layer over raw SQL. Inertia needs a live connection to the server: that holds at county offices because the binary runs on the relay, but not in the field, hence the Tauri app.

Sources for this stack: Laravel Rust [directory structure](https://laravel.com/rust/docs/structure), [database](https://laravel.com/rust/docs/database#drivers) and [deployment](https://laravel.com/rust/docs/deployment) docs.

The architecture diagram below shows the tiers and how data moves.

&#91;embedded content: SLIMS architecture · four tiers, store-and-forward\]

The county relay is the key piece: officers keep working through outages, and rights only change after the state hub issues a parcel lock.

## Anti-land-grabbing safeguards

Land grabbing in South Sudan usually takes four forms: double allocation of the same plot, allocation by officials without authority or consultation, large concessions taken from communities, and forged or backdated documents. Each has a specific control.

| Threat | Control in SLIMS | Legal hook |
| --- | --- | --- |
| Double allocation of one plot | One live ownership right per parcel enforced in the database; parcel lock at the authoritative tier before any approval; overlap detection on every polygon | s.53, s.60 |
| Allocation without authority | Role and geography limits per body; threshold routing (250 feddans) cannot be bypassed; two-person rule; named officer and reasons on every decision | s.15, s.27, s.46, s.50 |
| Allocation without consultation | Approval button disabled until a consultation record and a closed public notice period exist | s.41, s.63 |
| Concessions over community land | Community land layer visible to all approvers; investor files public; benefit agreement and ESIA mandatory | s.27, s.61–63, s.70 |
| Forged or backdated titles | QR-verifiable certificates; hash-chained audit log replicated nationally; timestamps from the authoritative tier, not the device | s.57 |
| Insider manipulation of records | No deletes; versioned corrections need reason and second approver; read-only oversight access for auditors and civil society | s.90 |
| Excessive holdings | Ceiling per party computed across all parcels and states | s.15(4) land ceiling by regulation |
| Women and heirs dispossessed | Spouse and heir capture on transfers; consent recorded; succession case required for deceased owners | s.13 |
| Grazing and water routes enclosed | Protected stock-route and water-point layers block applications; obstruction reports become s.68 offence cases | s.66–68 |

**Transparency outputs, published monthly:** allocations by county, land class, area, gender and nationality of grantee; open disputes and caveats; investment leases with area and term; expropriations and compensation paid versus agreed; and an anomaly report (officers with unusual approval volumes, applications approved faster than the notice period allows, parcels transferred more than twice in a year).

## Phases, timeline and pilots

Four phases over 36 months, each closed by a gate the governance board signs. The roadmap is drawn below; the deliverables are listed here.

&#91;embedded content: SLIMS roadmap · 4 phases over 36 months\]

Phases overlap by a few months so the next build starts while the previous one is being piloted.

**Phase 0: Foundation (months 1–6).** Legal and institutional readiness. Draft the s.101 regulation on electronic registration, e-signatures and fee schedules; set up the governance board; select the pilot state and two counties; baseline survey of existing paper registries; detailed requirements and LADM profile; procurement of devices and county relay hardware. *Gate: regulation submitted, pilot MoUs signed, design approved.*

**Phase 1: Registry core and pilot (months 7–15).** Modules 1–3 (cadastre, registry, customary recorder), offline field app, county relay, state hub. Pilot in one urban county (high transaction volume, land-grabbing pressure) and one rural county (customary and pastoral land). Digitise active paper files in the pilot. *Gate: 5,000 parcels recorded, zero double allocations in pilot, sync working over the worst link, user satisfaction above 70%.*

**Phase 2: Transactions and enforcement (months 13–24).** Modules 4–7, 9 and 10: allocation and leasing, permitting, inspections and enforcement, disputes, public portal with SMS/USSD, revenue. Extend to all counties of the pilot state. *Gate: average allocation time within target, all fees collected electronically in the pilot state, first monthly transparency report published.*

**Phase 3: Investment, expropriation and scale (months 22–36).** Module 8; national registry and DR site; rollout to two more states; handover to a government operations unit. *Gate: three states live, government team running operations with vendor in support role only.*

**Pilot selection.** Pick one state where the state government is committed and security allows field teams to move. An urban county near the state capital tests double allocation, transfers, permits and enforcement. A rural county tests customary recording, community land enquiry, grazing layers and a community lease. Central Equatoria (Juba) has the most land-grabbing pressure but the most political risk; a calmer state may be a better first pilot, with Juba in Phase 2. This is the board's call.

**Pilot success measures**

- Parcels recorded and certificates issued, with the share issued to women or jointly.
- Time from application to decision, by workflow.
- Number of overlap conflicts detected and resolved.
- Disputes opened versus resolved at mediation level.
- Days of data lag between payam and state.
- Revenue collected and reconciled.

## Team and budget ranges

Plan for a core team of about 22 people at peak, plus field registration crews hired per campaign, and a total of **USD 6.2 to 11.9 million over 36 months**. These are planning estimates from comparable fit-for-purpose land programmes, not quotes; refine them in Phase 0.

**Core team**

| Role | Count at peak | Notes |
| --- | --- | --- |
| Programme director | 1 | Reports to the governance board |
| Land law and policy adviser | 1 | Drafts s.101 regulation, maps every rule |
| Business analysts (land administration) | 2 | Ex-registry or survey staff preferred |
| Solution architect (Rust, Laravel Rust, sync) | 1 | Ideally from the birth registry team |
| Rust developers (Laravel Rust) | 4 | Handlers, models, workflows, rules, sync-core, signing |
| Rust and mobile developer (Tauri) | 1 | Field app shell, Android builds, device enrollment |
| Front-end developers (React, Inertia, shadcn/ui, Tailwind) | 2 | Officer app, portal, shared components for the field app |
| GIS engineer and cadastral data specialist | 2 | PostGIS layer, Martin tiles, imagery, overlap rules |
| QA and test engineers | 2 | Includes offline and sync testing |
| DevOps and infrastructure | 2 | Data centre, relays, systemd deploys, backups, security |
| Training and change management leads | 2 | Train-the-trainer for counties and chiefs |
| Community engagement and gender specialist | 1 | Consultation design, women's rights safeguards |
| M&E officer | 1 | Pilot measures, transparency reports |
| Field crews (per campaign) | 3–5 teams of 4 | Surveyor, clerk, para-legal, community mobiliser |

Rust developers are scarcer and dearer than PHP developers in the region, so plan to hire two experienced Rust leads and train the rest; the budget range already allows for this.

**Budget ranges (USD thousands)**

| Line | Low | High |
| --- | --- | --- |
| Software design, build and integration (36 months) | 2,000 | 3,500 |
| Field registration campaigns (pilot state plus two states) | 1,200 | 2,500 |
| Hardware: county relays, state hubs, tablets, solar, data centre share | 800 | 1,500 |
| Imagery, GNSS survey kits, GIS | 400 | 900 |
| Training and change management | 400 | 800 |
| Legal drafting, consultations, public awareness | 300 | 600 |
| Connectivity (VSAT and mobile data, 3 years) | 300 | 600 |
| Governance, M&E, independent audit | 200 | 400 |
| Contingency (10%) | 560 | 1,080 |
| **Total** | **6,160** | **11,880** |

**Running cost after handover:** roughly USD 0.8 to 1.5 million a year for staff, connectivity, hardware replacement and support. Fees, ground rent and lease revenue (s.97, s.100) should cover a growing share; set a target in the Phase 0 business case.

**Likely funders:** the national and state governments, with development partners active in land governance in South Sudan (FAO, IGAD's Land Governance Unit, UN-Habitat, World Bank, AfDB). Phase 0 should produce a fundable proposal.

## Risks, governance and next steps

**Top risks**

| Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- |
| Powerful actors resist a system that exposes irregular allocations | High | High | High-level sponsor (Minister and Governor); civil society on the board; publish anomaly reports; start where political will exists |
| Digital register not legally authoritative | Medium | High | s.101 regulation in Phase 0; run paper and digital in parallel during pilot; certificates printed and signed |
| Registration legitimises past land grabs | Medium | High | 30-day public display with objections; caveats on disputed parcels; s.90 review of recent allocations before titling |
| Insecurity stops field work | High | Medium | Pilot in a stable area; flexible campaign schedule; offline-first so partial work is never lost |
| Customary leaders feel bypassed | Medium | High | Chiefs are formal users with their own role; mediation stays with them; train them first |
| Women and minority claims excluded in consultations | High | High | Mandatory gender counts in consultations, women's representative sign-off (s.45, s.49), joint titling option |
| Connectivity and power failures | High | Medium | Solar relays, store-and-forward, USB courier fallback |
| Staff turnover and low digital skills | High | Medium | Train-the-trainer, simple field UI, local support desk per state |
| Funding gap after pilot | Medium | High | Revenue model from fees and rent; phased funding gates; donor co-financing |
| Data loss or tampering | Low | High | Hash chain, replicated audit log, encrypted off-site backup, independent annual audit |
| Ambiguous provisions (s.51 appeal route, closed s.78 window) | Medium | Medium | Configurable rules; legal adviser tracks clarifications; regulation fixes them |

**Governance**

- **Steering board** chaired by the Ministry of Lands, with the State Ministry of each live state, the Land Commission, a Traditional Authority representative, a women's representative, a civil society representative, and the Investment Authority. Meets quarterly, signs each phase gate.
- **Technical design authority** under the programme director, owning the data model, rules and security.
- **Independent oversight**: an annual external audit of data integrity and allocation patterns, with findings published.
- **Data protection**: personal data limited to what the Act requires; public portal shows parcel status, not owners' personal details, unless the board decides otherwise.
- **Ownership**: source code, data and infrastructure owned by the government; open-source licence for the core where allowed so it can be reused across states.

**Next steps for the next 60 days**

- [ ] Brief the Ministry of Lands and one candidate pilot state; get a named sponsor.
- [ ] Commission the legal review and draft the s.101 regulation on electronic registration.
- [ ] Assess existing paper registries and any GIS data in the pilot state.
- [ ] Build a Laravel Rust spike: the sync-core crate on the birth registry's store-and-forward design, an outbox, a parcel lock and one PostGIS overlap query, tested over a deliberately bad link.
- [ ] Prepare a Phase 0 budget and concept note for development partners.

**Sources**

- [Land Act, 2009 (FAOLEX PDF)](https://faolex.fao.org/docs/pdf/ssd181072.pdf) and [FAOLEX record](https://faolex.fao.org/en/documents/LEX-FAOC181072/land-act-2009-ssd-2009)
- [Eye Radio: Land minister tables draft National Land Policy 2023 in parliament](https://www.eyeradio.org/land-minister-tables-draft-national-land-policy-2023-in-parliament/)
- [GeoCivix land management software](https://geocivix.com/land-management-software/)
- OpenGov, CitizenServe and CivicPlus feature descriptions are from general product knowledge, not pages opened for this plan.
