# B3.6 Zoning layers and land-use plans with effective dates

Serves US-SMA-03 (decide zoning) and lays the ground for BR-PRM-01, BR-PRM-02 and BR-ALC-07, which the permit and allocation checks (B9.1, B9.2, B8) will call.

## What it does

- A **zoning plan** covers one State (the State zones land, BR-PRM-01). It has a name, a gazette reference, an effective date (a calendar day) and one or more **zones**.
- Each zone has one land use and a polygon or multipolygon boundary. Land uses: residential, commercial, industrial, mixed use, agricultural, pastoral and grazing, forest, conservation, public facilities, open space.
- Zones of one plan may not overlap by more than the overlap tolerance in the rule set in force (default 5 m²), so a place has one zoning on a given day.
- **Two-person rule** (BR-GEN-03): a State Ministry approver (SMA) holding the State proposes the plan; a second SMA adopts or rejects it with reasons. The proposer cannot decide their own plan. The decision type is `zoning_plan.adopt`.
- A plan cannot take effect in the past, either when proposed or when adopted. Two adopted plans for the same State cannot start on the same day.
- **Effective dates**: the plan in force for a State on a date is its latest adopted plan whose effective date has arrived. A later plan replaces the earlier one from its date; earlier plans stay on record, so an application dated before the change is still checked against the old plan.
- **Zoning check**: `zoning::for_parcel(parcel_id, date)` returns the zones in force over a parcel on that date, with the overlap area, largest first. The Zoning page offers the same check by parcel ID and date.
- **Tiers**: plans are adopted only at the top tier. On adoption the hub pushes a `zoning_plan_adopted` event down the feed with every zone, and county offices store it so their own checks work offline. A county office refuses to propose a plan.

## Screens

- `/zoning-plans`: all plans with status (proposed, adopted, rejected, in force), and the parcel zoning check. Every signed-in officer may open it.
- `/zoning-plans/new`: the plan form, for SMA officers only. Zones are entered as WKT until the map viewer (B3.9) lands.
- `/zoning-plans/{plan}`: the plan, a small map of its zones by land use, the zone table, and the adopt or reject form for SMA officers while the plan is proposed.

All three pages are in English and Arabic and stay under the 200 KB first-visit budget; the forms load after first paint.

## Data

- `zoning_plans`: id, name, jurisdiction_path, status (proposed, adopted, rejected), effective_from (date), gazette_ref, decision_id, received_from_upstream, created_at. A unique index stops two adopted plans for one State starting on the same day.
- `zones`: plan_id, land_use, label, boundary (MultiPolygon, 4326, must be valid), area_m2. GiST index on the boundary.

## Left for later

- Rezoning cases with CLA recommendation, consultation and public notice (B9.2, BR-PRM-04).
- Calling the zoning check from permit and allocation rule checks (B9.1, B8, BR-ALC-07).
- Drawing zones on the map instead of pasting WKT (B3.9).
