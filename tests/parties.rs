mod support;

use app::actions::documents;
use ladm_domain::{LandEvent, MemberRole, Membership, Party, PartyType};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use support::{Tablet, bundle, officer};

const PDF: &[u8] = b"%PDF-1.4\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n";

fn statement(witness: &str) -> Vec<u8> {
    format!("{}% statement of {witness}\n", String::from_utf8_lossy(PDF)).into_bytes()
}

async fn record(app: &Application, clerk: &app::models::User, form: &[(&str, &str)]) -> String {
    app.post("/parties")
        .acting_as(clerk)
        .form(form.to_vec())
        .await
        .assert_redirect();
    let name = form.iter().find(|(field, _)| *field == "name").expect("a name").1;

    laravel::db::query!("SELECT id::text FROM parties WHERE name = {name}")
        .scalar::<String>()
        .await
        .unwrap()
        .expect("the party was recorded")
}

#[laravel::test]
async fn an_officer_records_a_person_with_a_national_id(app: Application) -> laravel::Result<()> {
    let clerk = officer("REG", None).await?;

    let party_id = record(
        &app,
        &clerk,
        &[
            ("party_type", "person"),
            ("name", "Achol Deng Garang"),
            ("gender", "female"),
            ("nationality", "ss"),
            ("national_id", "SS-0042-77"),
        ],
    )
    .await;

    app.assert_database_has(
        "parties",
        json!({ "id": party_id, "party_type": "person", "nationality": "SS", "office_id": "test-county" }),
    )
    .await;
    app.assert_database_has(
        "identity_evidence",
        json!({ "party_id": party_id, "kind": "national_id", "reference": "SS-0042-77" }),
    )
    .await;
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "party", "entity_id": party_id, "action": "recorded" }),
    )
    .await;

    let outbox = laravel::db::query!("SELECT envelope->'event'->>'type' FROM sync_outbox ORDER BY sequence")
        .select_as::<String>()
        .await?;
    assert_eq!(outbox, ["party_recorded", "identity_evidence_recorded"]);

    app.get(format!("/parties/{party_id}"))
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("Parties/Show")
        .equals("party.name", "Achol Deng Garang")
        .equals("party.standing.identity_proven", true)
        .equals("party.standing.is_citizen", true);

    Ok(())
}

#[laravel::test]
async fn a_foreign_person_is_not_a_citizen(app: Application) -> laravel::Result<()> {
    let clerk = officer("REG", None).await?;

    let party_id = record(
        &app,
        &clerk,
        &[("party_type", "person"), ("name", "Jane Okello"), ("nationality", "UG")],
    )
    .await;

    app.get(format!("/parties/{party_id}"))
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .equals("party.standing.is_citizen", false)
        .equals("party.standing.identity_proven", false);

    Ok(())
}

#[laravel::test]
async fn parties_that_break_the_rules_are_refused(app: Application) -> laravel::Result<()> {
    let clerk = officer("REG", None).await?;
    record(
        &app,
        &clerk,
        &[
            ("party_type", "person"),
            ("name", "Ladu Wani"),
            ("nationality", "SS"),
            ("national_id", "SS-1"),
        ],
    )
    .await;

    let refused: [&[(&str, &str)]; 4] = [
        &[("party_type", "person"), ("name", "No Nationality")],
        &[
            ("party_type", "community"),
            ("name", "Gemmaiza"),
            ("national_id", "SS-2"),
        ],
        &[("party_type", "clan"), ("name", "Bari"), ("nationality", "SS")],
        &[
            ("party_type", "person"),
            ("name", "Ladu Wani Again"),
            ("nationality", "SS"),
            ("national_id", "SS-1"),
        ],
    ];
    for form in refused {
        app.post("/parties")
            .acting_as(&clerk)
            .form(form.to_vec())
            .await
            .assert_invalid(&["party_type"]);
    }

    app.post("/parties")
        .acting_as(&clerk)
        .form([("party_type", "chief"), ("name", "x")])
        .await
        .assert_invalid(&["party_type"]);
    app.assert_database_count("parties", 1).await;

    Ok(())
}

#[laravel::test]
async fn only_officers_record_and_read_parties(app: Application) -> laravel::Result<()> {
    let applicant = officer("CIT", None).await?;
    let auditor = officer("AUD", None).await?;

    app.get("/parties").await.assert_redirect_to("/login");
    app.get("/parties").acting_as(&applicant).await.assert_forbidden();
    app.get("/parties/new").acting_as(&auditor).await.assert_forbidden();
    app.post("/parties")
        .acting_as(&auditor)
        .form([("party_type", "community"), ("name", "Gemmaiza")])
        .await
        .assert_forbidden();

    app.get("/parties")
        .acting_as(&auditor)
        .await
        .assert_inertia()
        .component("Parties/Index")
        .equals("canRecord", false);

    Ok(())
}

#[laravel::test]
async fn the_register_is_searched_by_name_or_id(app: Application) -> laravel::Result<()> {
    let clerk = officer("PLC", None).await?;
    record(
        &app,
        &clerk,
        &[
            ("party_type", "person"),
            ("name", "Achol Deng"),
            ("nationality", "SS"),
            ("national_id", "SS-9"),
        ],
    )
    .await;
    record(
        &app,
        &clerk,
        &[("party_type", "community"), ("name", "Gemmaiza community")],
    )
    .await;

    app.get("/parties?q=gemmaiza")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("parties", 1)
        .equals("parties.0.name", "Gemmaiza community")
        .equals("parties.0.standing.needs_trustees", true);
    app.get("/parties?q=SS-9")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("parties", 1)
        .equals("parties.0.name", "Achol Deng");
    app.get("/parties?party_type=person")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("parties", 1);

    Ok(())
}

#[laravel::test]
async fn two_different_witnesses_prove_a_person_without_an_id(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let clerk = officer("TA", None).await?;
    let party_id = record(
        &app,
        &clerk,
        &[
            ("party_type", "person"),
            ("name", "Lokule Tombe"),
            ("nationality", "SS"),
        ],
    )
    .await;
    let page = format!("/parties/{party_id}");
    let evidence = format!("{page}/identity-evidence");

    app.post(&evidence)
        .acting_as(&clerk)
        .form([("kind", "witness_statement"), ("witness_name", "Chief Ladu")])
        .await
        .assert_invalid(&["kind"]);

    for witness in ["Chief Ladu", "chief  ladu", "Mama Poni"] {
        app.post(&evidence)
            .acting_as(&clerk)
            .header("referer", page.as_str())
            .attach("file", Attachment::from_data(statement(witness), "statement.pdf"))
            .form([("kind", "witness_statement"), ("witness_name", witness)])
            .await
            .assert_redirect();

        let proven = witness == "Mama Poni";
        app.get(&page)
            .acting_as(&clerk)
            .await
            .assert_inertia()
            .equals("party.standing.identity_proven", proven);
    }

    app.assert_database_count("identity_evidence", 3).await;
    assert_eq!(documents::for_entity("party", &party_id).await?.len(), 3);
    app.assert_database_has("documents", json!({ "doc_type": "witness_statement" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_company_is_proven_by_its_registration_certificate(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let clerk = officer("REG", None).await?;
    let party_id = record(
        &app,
        &clerk,
        &[
            ("party_type", "company"),
            ("name", "Nile Agro Ltd"),
            ("nationality", "SS"),
            ("registration_number", "CR-2024-311"),
        ],
    )
    .await;
    let evidence = format!("/parties/{party_id}/identity-evidence");

    app.post(&evidence)
        .acting_as(&clerk)
        .form([("kind", "national_id"), ("reference", "SS-5")])
        .await
        .assert_invalid(&["kind"]);
    app.post(&evidence)
        .acting_as(&clerk)
        .attach("file", Attachment::from_data(PDF.to_vec(), "certificate.pdf"))
        .form([("kind", "registration_certificate"), ("reference", "CR-2024-311")])
        .await
        .assert_redirect();

    app.get(format!("/parties/{party_id}"))
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .equals("party.standing.identity_proven", true)
        .has_count("documents", 1);

    Ok(())
}

#[laravel::test]
async fn a_community_takes_rights_only_once_it_has_a_trustee(app: Application) -> laravel::Result<()> {
    let clerk = officer("TA", None).await?;
    let community = record(&app, &clerk, &[("party_type", "community"), ("name", "Gemmaiza")]).await;
    let chief = record(
        &app,
        &clerk,
        &[
            ("party_type", "person"),
            ("name", "Chief Ladu"),
            ("nationality", "SS"),
            ("national_id", "SS-100"),
        ],
    )
    .await;
    let company = record(
        &app,
        &clerk,
        &[
            ("party_type", "company"),
            ("name", "Nile Agro Ltd"),
            ("nationality", "SS"),
            ("registration_number", "CR-1"),
        ],
    )
    .await;
    let page = format!("/parties/{community}");
    let members = format!("{page}/members");

    app.get(&page)
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .equals("party.standing.needs_trustees", true);

    app.post(&members)
        .acting_as(&clerk)
        .form([("member", "CR-1"), ("role", "trustee")])
        .await
        .assert_invalid(&["member"]);
    app.post(&members)
        .acting_as(&clerk)
        .form([("member", "nobody"), ("role", "trustee")])
        .await
        .assert_invalid(&["member"]);
    app.post(format!("/parties/{chief}/members"))
        .acting_as(&clerk)
        .form([("member", community.as_str()), ("role", "member")])
        .await
        .assert_invalid(&["member"]);

    app.post(&members)
        .acting_as(&clerk)
        .header("referer", page.as_str())
        .form([("member", "SS-100"), ("role", "trustee")])
        .await
        .assert_redirect();
    app.post(&members)
        .acting_as(&clerk)
        .form([("member", company.as_str()), ("role", "member")])
        .await
        .assert_redirect();

    app.get(&page)
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .equals("party.standing.needs_trustees", false)
        .has_count("members", 2)
        .equals("members.0.role", "trustee")
        .equals("members.0.member_party_id", chief.as_str());
    app.get(format!("/parties/{chief}"))
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .has_count("members", 1)
        .equals("members.0.group_name", "Gemmaiza");

    Ok(())
}

#[laravel::test]
async fn a_family_s_shares_never_add_up_to_more_than_the_whole(app: Application) -> laravel::Result<()> {
    let clerk = officer("REG", None).await?;
    let family = record(&app, &clerk, &[("party_type", "family"), ("name", "Wani family")]).await;
    let mut heirs = Vec::new();
    for (name, id) in [("Ladu Wani", "SS-1"), ("Poni Wani", "SS-2")] {
        heirs.push(
            record(
                &app,
                &clerk,
                &[
                    ("party_type", "person"),
                    ("name", name),
                    ("nationality", "SS"),
                    ("national_id", id),
                ],
            )
            .await,
        );
    }
    let members = format!("/parties/{family}/members");

    app.post(&members)
        .acting_as(&clerk)
        .form([("member", "SS-1"), ("role", "heir"), ("share", "0.6")])
        .await
        .assert_redirect();
    app.post(&members)
        .acting_as(&clerk)
        .form([("member", "SS-2"), ("role", "heir"), ("share", "0.5")])
        .await
        .assert_invalid(&["member"]);
    app.post(&members)
        .acting_as(&clerk)
        .form([("member", "SS-2"), ("role", "heir"), ("share", "0.4")])
        .await
        .assert_redirect();

    app.assert_database_count("group_members", 2).await;

    Ok(())
}

#[laravel::test]
async fn parties_captured_on_a_tablet_are_projected(app: Application) -> laravel::Result<()> {
    let mut tablet = Tablet::enrolled().await?;
    let (community, chief) = (laravel::str::uuid().to_string(), laravel::str::uuid().to_string());
    let party = |party_id: &str, party_type, name: &str, nationality: Option<&str>| {
        LandEvent::PartyRecorded(Party {
            party_id: party_id.into(),
            party_type,
            name: name.into(),
            gender: None,
            nationality: nationality.map(String::from),
            national_id: None,
            registration_number: None,
        })
    };
    let envelopes = [
        tablet.seal(party(&community, PartyType::Community, "Gemmaiza", None)),
        tablet.seal(party(&chief, PartyType::Person, "Chief Ladu", Some("SS"))),
        tablet.seal(LandEvent::PartyMemberAdded(Membership {
            group_party_id: community.clone(),
            member_party_id: chief.clone(),
            role: MemberRole::Trustee,
            share: None,
        })),
        tablet.seal(party(
            &laravel::str::uuid().to_string(),
            PartyType::Clan,
            "Bari",
            Some("SS"),
        )),
    ];

    app.post("/api/sync/bundles")
        .header("content-type", "application/json")
        .body(bundle(&envelopes))
        .await
        .assert_ok()
        .assert_json(json!({
            "accepted": 4,
            "rejected": [{ "sequence": 4, "reason": "communities, clans, families and government bodies have no nationality" }],
        }));

    app.assert_database_has("parties", json!({ "id": community, "device_id": "tablet-7" }))
        .await;
    app.assert_database_has(
        "group_members",
        json!({ "group_party_id": community, "member_party_id": chief, "role": "trustee" }),
    )
    .await;
    app.assert_database_count("parties", 2).await;

    Ok(())
}
