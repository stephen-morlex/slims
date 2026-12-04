mod support;

use app::actions::documents;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use support::officer;

const PDF: &[u8] = b"%PDF-1.4\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n";

/// A tiny but well-formed WAV recording.
fn wav() -> Vec<u8> {
    let samples = [0u8; 64];
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + samples.len() as u32).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&8000u32.to_le_bytes());
    bytes.extend_from_slice(&8000u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&8u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&samples);
    bytes
}

#[laravel::test]
async fn an_officer_stores_evidence_under_its_hash(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(documents::DISK)?;
    let clerk = officer("PLC", None).await?;
    let sha256 = signing::sha256_hex(PDF);

    app.post("/documents")
        .acting_as(&clerk)
        .attach("file", Attachment::from_data(PDF.to_vec(), "minutes.pdf"))
        .form([
            ("doc_type", "consultation_minutes"),
            ("entity_type", "case"),
            ("entity_id", "ALLOC-7"),
        ])
        .await
        .assert_redirect();

    disk.assert_contents(&format!("{}/{}/{sha256}.pdf", &sha256[..2], &sha256[2..4]), PDF)
        .await;
    app.assert_database_has(
        "documents",
        json!({ "sha256": sha256, "doc_type": "consultation_minutes", "mime_type": "application/pdf" }),
    )
    .await;
    app.assert_database_has(
        "document_links",
        json!({ "entity_type": "case", "entity_id": "ALLOC-7" }),
    )
    .await;
    assert_eq!(documents::for_entity("case", "ALLOC-7").await?.len(), 1);

    let outbox = laravel::db::query!("SELECT envelope->'event'->>'type' FROM sync_outbox")
        .select_as::<String>()
        .await?;
    assert_eq!(outbox, ["document_attached"]);

    Ok(())
}

#[laravel::test]
async fn the_same_file_is_stored_once_and_linked_twice(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let clerk = officer("PLC", None).await?;

    for case in ["ALLOC-7", "DISP-2"] {
        app.post("/documents")
            .acting_as(&clerk)
            .attach("file", Attachment::from_data(PDF.to_vec(), "minutes.pdf"))
            .form([
                ("doc_type", "consultation_minutes"),
                ("entity_type", "case"),
                ("entity_id", case),
            ])
            .await
            .assert_redirect();
    }

    app.assert_database_count("documents", 1).await;
    app.assert_database_count("document_links", 2).await;

    Ok(())
}

#[laravel::test]
async fn a_file_of_an_unknown_kind_is_refused(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let clerk = officer("PLC", None).await?;

    app.post("/documents")
        .acting_as(&clerk)
        .attach("file", Attachment::from_data(b"plain text".to_vec(), "notes.pdf"))
        .form([("doc_type", "other")])
        .await
        .assert_invalid(&["file"]);

    app.assert_database_count("documents", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_audio_document_must_be_a_recording(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let clerk = officer("PLC", None).await?;

    app.post("/documents")
        .acting_as(&clerk)
        .attach("file", Attachment::from_data(PDF.to_vec(), "statement.pdf"))
        .form([("doc_type", "audio")])
        .await
        .assert_invalid(&["doc_type"]);

    Ok(())
}

#[laravel::test]
async fn only_officers_handle_evidence(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let applicant = officer("CIT", None).await?;

    app.post("/documents")
        .acting_as(&applicant)
        .attach("file", Attachment::from_data(PDF.to_vec(), "minutes.pdf"))
        .form([("doc_type", "other")])
        .await
        .assert_forbidden();
    app.get("/documents/new").acting_as(&applicant).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn oral_evidence_keeps_every_transcript_revision(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let clerk = officer("PLC", None).await?;
    let response = app
        .post("/documents")
        .acting_as(&clerk)
        .attach("file", Attachment::from_data(wav(), "elder.wav"))
        .form([
            ("doc_type", "audio"),
            ("entity_type", "dispute"),
            ("entity_id", "DISP-2"),
        ])
        .await;
    let location = response.header("location").unwrap().to_string();

    app.post(format!("{location}/transcripts"))
        .acting_as(&clerk)
        .form([("language", "apd"), ("body", "The boundary is the old mango tree.")])
        .await
        .assert_redirect();
    app.post(format!("{location}/transcripts"))
        .acting_as(&clerk)
        .form([
            ("language", "apd"),
            ("body", "The boundary is the old mango tree by the river."),
        ])
        .await
        .assert_redirect();

    app.get(&location)
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .component("Documents/Show")
        .equals("integrity.status", "intact")
        .equals("transcripts.0.revision", 2)
        .equals("transcripts.0.body", "The boundary is the old mango tree by the river.")
        .equals("transcripts.1.revision", 1);

    Ok(())
}

#[laravel::test]
async fn only_recordings_take_a_transcript(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let clerk = officer("PLC", None).await?;
    let location = app
        .post("/documents")
        .acting_as(&clerk)
        .attach("file", Attachment::from_data(PDF.to_vec(), "minutes.pdf"))
        .form([("doc_type", "consultation_minutes")])
        .await
        .header("location")
        .unwrap()
        .to_string();

    app.post(format!("{location}/transcripts"))
        .acting_as(&clerk)
        .form([("language", "en"), ("body", "text")])
        .await
        .assert_invalid(&["body"]);

    Ok(())
}

#[laravel::test]
async fn an_altered_file_is_detected_and_not_served(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(documents::DISK)?;
    let clerk = officer("PLC", None).await?;
    let auditor = officer("AUD", None).await?;
    let location = app
        .post("/documents")
        .acting_as(&clerk)
        .attach("file", Attachment::from_data(PDF.to_vec(), "minutes.pdf"))
        .form([("doc_type", "consultation_minutes")])
        .await
        .header("location")
        .unwrap()
        .to_string();

    app.get(format!("{location}/file"))
        .acting_as(&auditor)
        .await
        .assert_ok();

    let sha256 = signing::sha256_hex(PDF);
    let path = format!("{}/{}/{sha256}.pdf", &sha256[..2], &sha256[2..4]);
    disk.put(&path, b"%PDF-1.4 forged".as_slice()).await?;

    app.get(&location)
        .acting_as(&auditor)
        .await
        .assert_inertia()
        .equals("integrity.status", "altered");
    app.get(format!("{location}/file"))
        .acting_as(&auditor)
        .await
        .assert_status(409);

    app.command("documents:verify").await.assert_failed();

    Ok(())
}

#[laravel::test]
async fn stored_evidence_cannot_be_edited_or_deleted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(documents::DISK)?;
    let clerk = officer("PLC", None).await?;
    app.post("/documents")
        .acting_as(&clerk)
        .attach("file", Attachment::from_data(PDF.to_vec(), "minutes.pdf"))
        .form([("doc_type", "consultation_minutes")])
        .await
        .assert_redirect();

    assert!(
        laravel::db::query!("UPDATE documents SET doc_type = 'other'")
            .update()
            .await
            .is_err()
    );
    assert!(laravel::db::query!("DELETE FROM documents").update().await.is_err());

    Ok(())
}
