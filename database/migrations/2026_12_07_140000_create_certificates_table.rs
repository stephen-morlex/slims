use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "ALTER TABLE documents DROP CONSTRAINT documents_doc_type_check;
        ALTER TABLE documents ADD CONSTRAINT documents_doc_type_check CHECK (doc_type IN (
            'application', 'consultation_minutes', 'witness_statement', 'audio', 'survey_plan',
            'approval', 'court_order', 'gazette', 'photo', 'other', 'certificate'
        ));

        -- One counter per issuing office and year, so tiers number certificates without coordinating.
        CREATE TABLE certificate_serials (
            office_id text NOT NULL,
            year integer NOT NULL,
            last integer NOT NULL,
            PRIMARY KEY (office_id, year)
        );

        CREATE TABLE certificates (
            id uuid PRIMARY KEY,
            number text NOT NULL,
            copy integer NOT NULL CHECK (copy > 0),
            kind text NOT NULL CHECK (kind IN ('title', 'customary')),
            folio_id uuid NOT NULL REFERENCES folios (id),
            parcel_id uuid NOT NULL REFERENCES parcels (id),
            document_id uuid NOT NULL REFERENCES documents (id),
            register_sha256 text NOT NULL,
            verification_token text NOT NULL UNIQUE,
            reason text,
            issued_by bigint REFERENCES users (id),
            office_id text NOT NULL,
            issued_at timestamptz NOT NULL,
            UNIQUE (number, copy),
            CHECK (copy = 1 OR reason IS NOT NULL)
        );
        CREATE INDEX certificates_folio_index ON certificates (folio_id, issued_at);

        CREATE VIEW certificate_list AS
        SELECT c.id::text AS id, c.number, c.copy, c.kind, c.folio_id::text AS folio_id,
               c.parcel_id::text AS parcel_id, c.document_id::text AS document_id, c.register_sha256,
               c.verification_token, c.reason, c.office_id,
               to_char(c.issued_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS issued_at
        FROM certificates c;

        CREATE TRIGGER certificates_no_update_or_delete BEFORE UPDATE OR DELETE ON certificates
            FOR EACH ROW EXECUTE FUNCTION evidence_is_append_only();",
    )
    .unprepared()
    .await?;

    Ok(())
}
