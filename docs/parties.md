# Parties register (B4.2)

Dec 6, 2026

The parties register holds everyone who can hold a right: persons, customary groups (community, clan, family), associations, companies and government bodies (BR-PAR-01). It sits in the Parties context of the [architecture](architecture-user-stories-business-rules.md) and feeds the folio and rights work in B4.3, B4.4, B6.2 and B8.3.

## What is stored

| Table | Holds | Notes |
| --- | --- | --- |
| `parties` | Type, name, sex (persons only), nationality or country of registration, national ID (persons), registration number (bodies), office and device of capture | National IDs are unique. Communities, clans, families and government bodies carry no nationality. |
| `group_members` | Group, member, role (trustee, member, heir), optional share | Only communities, clans, families and associations have members. A trustee must be a person. A group's shares never add up to more than one. |
| `identity_evidence` | Kind (national ID, passport, witness statement, registration certificate), number, witness name, backing document | A witness statement needs its witness and its signed statement or recording. The document itself lives in the evidence store, linked to the party. |

All three tables are append-only, like the evidence store: nothing is updated or deleted (BR-GEN-01). Corrections arrive with B4.12.

## Rules applied

- **BR-PAR-05 identity.** A person is proven by a national ID or passport, or where none exists by statements from two different witnesses (names compared without case or extra spaces). A company, association or government body is proven by its registration certificate. A national ID typed on the new-party form is recorded as evidence straight away.
- **BR-PAR-02 citizenship.** A person, company or association whose nationality is not `SS` is shown as "lease only". Refusing freehold or customary ownership to them happens when rights are registered (B4.3), using `Standing.is_citizen`.
- **BR-PAR-03 trustees.** A customary group or association with no trustee or member is flagged "needs a trustee". B4.3 should refuse to register a right to a party whose `Standing.needs_trustees` is true.
- **BR-GEN-06 and BR-PAR-04.** Sex is recorded for statistics only. No rule reads it.

## Sync

Each write is a signed `LandEvent` (`party_recorded`, `party_member_added`, `identity_evidence_recorded`) sealed into the outbox first and projected from it, so parties captured on a tablet arrive the same way as ones entered at a desk. These are low-risk events and need no parcel lock. A tier that receives an event breaking a rule above rejects it with the reason, as it does for parcels. The document link travels as its own `document_attached` event.

## Screens and access

| Path | What | Who |
| --- | --- | --- |
| `/parties` | Search by name, national ID or registration number, filter by type; newest 50 matches | Officers who handle evidence, and auditors (read only) |
| `/parties/new` | Record a party | Officers who handle evidence (TA, PLC, CLA, SUR, INS, REG, SMA, IA, CC, LC, CRT) |
| `/parties/{id}` | Details, standing, trustees and members, groups it belongs to, identity evidence, documents | As `/parties`; forms only for officers who handle evidence |

Members are added by party ID, national ID or registration number. Pages are in English and Arabic, and each stays under the 200 KB first-paint budget by loading its forms after the page paints.

## Left for later

- Editing or correcting a party (B4.12) and ending a membership.
- Photos and biometric templates from the data model.
- Duplicate detection beyond the unique national ID (for example similar names in the same payam).
