# Folios with rights and encumbrances (B4.3)

Dec 7, 2026

A folio (the LADM basic administrative unit) is the register page for one parcel. It lists the parcel's rights and encumbrances in the order they were registered (BR-REG-03, s.55, s.57). It builds on the rights table from B4.1 and the parties register from B4.2, and it is what certificates (B4.8), transfers (B4.9), corrections (B4.12) and subdivision (B3.8) will read and write.

## What is stored

| Table | Holds | Notes |
| --- | --- | --- |
| `folios` | Number, parcel, parent folio, status (open or closed), opened and closed times | At most one open folio per parcel, enforced by a partial unique index. `parent_folio_id` is there for subdivision and amalgamation (B3.8); nothing sets it yet. |
| `rights` (extended) | `folio_id`, `priority`, `ended_at` | Each right, restriction or encumbrance sits on a folio at a priority unique within that folio. Ended entries keep their priority. |

The folio number is `F-` followed by the first ten hex digits of the parcel ID, for example `F-3F2A9C01B7`. It comes from the parcel rather than a counter because each tier (county relay, state hub) projects the same registration events independently; a counter would give the same folio different numbers at different tiers. The migration opens a folio for every parcel that already had rights and numbers their entries by registration time.

## How entries land on a folio

- **The folio opens with the first entry.** Registering any right or restriction on a parcel with no folio opens one in the same transaction. A registrar does not open an empty folio by hand, which also means no new sync event type was needed.
- **Priority is the order of registration.** The folio row is locked (`FOR UPDATE`) while an entry takes the next number, so two entries never share a priority. A transfer ends the old right (its priority stays) and adds the new holder's right at the end.
- **A closed folio takes no new entries.** The projection refuses them with "the parcel's folio is closed".
- **The parcel lock still applies (BR-REG-02).** Every entry needs the recording office to hold the parcel's lock, and the lock is consumed on success, as before.

## Rules applied

- **BR-REG-03.** One folio per parcel, entries in priority order of registration.
- **BR-REG-01.** Unchanged: a second live ownership-class right is refused by the existing unique index.
- **BR-PAR-02 citizenship.** A recorded party that is not a citizen is refused freehold and customary ownership, on the web form and for events arriving from devices or relays. A lease to them is accepted.
- **BR-PAR-03 trustees.** A community, clan, family or association with no trustee or member is refused any right.

Both party rules apply when the holder reference names a recorded party. Older field captures and test fixtures name holders by free text (`party-akol`); those are still accepted, and the folio shows the raw reference instead of a name. Once devices capture parties (B4.2 sync) this gap can be closed by refusing unknown references.

## Screens and access

| Path | What | Who |
| --- | --- | --- |
| `/folios` | Search by folio number, parcel ID or live holder's name; newest 50 | Officers who handle evidence, and auditors (read only) |
| `/folios/{id}` | Property (parcel, location, area, status, parent), proprietorship, encumbrances and ended entries, each with its priority number; link to the parcel's audit trail | As above. Registrars (REG) also see the entry form when the folio is open. |
| `/parcels/{id}` | Now shows the parcel's folio, or for a parcel with none, the form that registers its first right | As before; the form only for registrars |
| `POST /parcels/{id}/rights` | Register a right (customary ownership, freehold, lease, sublease, usufruct, easement) or a restriction (mortgage, caveat, court order) to a party named by party ID, national ID or registration number | Registrars, with the parcel lock held by their office |

Rights are sealed as `right_granted` events and restrictions as `restriction_registered`, so they forward upstream like any other rights-changing event. Each registration is audited against the parcel (`right_registered`). The form only shows when the office holds the lock; otherwise the page points to Parcel locks.

Pages are in English and Arabic. Folio numbers, parcel IDs and party references are kept left to right inside Arabic pages. Each page stays under the 200 KB first-paint budget (Folios/Index 196.1 KB, Folios/Show 196.9 KB, Parcels/Show 197.2 KB), with the entry form and search bar loaded after first paint.

## Left for later

- Co-ownership shares on a folio (B4.4); today a second owner is refused.
- Term, rent and conditions on leases and other rights, and term validation (B4.5, done: see [right types](b4.5-right-types.md)).
- An open caveat blocking transfers, grants and mortgages (BR-REG-06, done in B4.5).
- Discharging or lifting entries from the web (B4.11, B10.2); today they end through `right_cancelled` and `right_transferred` events.
- Trustee duties shown on folios of land held in trust (B6.2, BR-CUS-07).
- Closing a folio and opening child folios on subdivision (B3.8), and certificates listing encumbrances in priority order (B4.8).
