use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE documents (
            id uuid PRIMARY KEY,
            sha256 text NOT NULL UNIQUE,
            doc_type text NOT NULL CHECK (doc_type IN (
                'application', 'consultation_minutes', 'witness_statement', 'audio', 'survey_plan',
                'approval', 'court_order', 'gazette', 'photo', 'other'
            )),
            mime_type text NOT NULL,
            size_bytes bigint NOT NULL,
            disk text NOT NULL,
            path text NOT NULL,
            original_name text NOT NULL,
            captured_by bigint REFERENCES users (id),
            device_id text,
            office_id text NOT NULL,
            created_at timestamptz NOT NULL
        );

        CREATE TABLE document_links (
            id bigserial PRIMARY KEY,
            document_id uuid NOT NULL REFERENCES documents (id),
            entity_type text NOT NULL,
            entity_id text NOT NULL,
            linked_by bigint REFERENCES users (id),
            created_at timestamptz NOT NULL,
            UNIQUE (document_id, entity_type, entity_id)
        );
        CREATE INDEX document_links_entity_index ON document_links (entity_type, entity_id);

        CREATE TABLE transcripts (
            id uuid PRIMARY KEY,
            document_id uuid NOT NULL REFERENCES documents (id),
            revision integer NOT NULL,
            language text NOT NULL,
            body text NOT NULL,
            sha256 text NOT NULL,
            transcribed_by bigint REFERENCES users (id),
            supersedes uuid REFERENCES transcripts (id),
            created_at timestamptz NOT NULL,
            UNIQUE (document_id, revision)
        );

        CREATE FUNCTION evidence_is_append_only() RETURNS trigger AS $$
        BEGIN
            RAISE EXCEPTION '% is append-only', TG_TABLE_NAME;
        END;
        $$ LANGUAGE plpgsql;

        CREATE TRIGGER documents_no_update_or_delete BEFORE UPDATE OR DELETE ON documents
            FOR EACH ROW EXECUTE FUNCTION evidence_is_append_only();
        CREATE TRIGGER document_links_no_update_or_delete BEFORE UPDATE OR DELETE ON document_links
            FOR EACH ROW EXECUTE FUNCTION evidence_is_append_only();
        CREATE TRIGGER transcripts_no_update_or_delete BEFORE UPDATE OR DELETE ON transcripts
            FOR EACH ROW EXECUTE FUNCTION evidence_is_append_only();",
    )
    .unprepared()
    .await?;

    Ok(())
}
