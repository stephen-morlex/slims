use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE parties (
            id uuid PRIMARY KEY,
            party_type text NOT NULL CHECK (party_type IN (
                'person', 'community', 'clan', 'family', 'association', 'company', 'government_body'
            )),
            name text NOT NULL CHECK (btrim(name) <> ''),
            gender text CHECK (gender IN ('female', 'male')),
            nationality char(2),
            national_id text,
            registration_number text,
            device_id text,
            office_id text NOT NULL,
            created_at timestamptz NOT NULL,
            CHECK (party_type = 'person' OR (gender IS NULL AND national_id IS NULL))
        );
        CREATE UNIQUE INDEX parties_national_id_unique ON parties (national_id) WHERE national_id IS NOT NULL;
        CREATE INDEX parties_name_index ON parties (lower(name));

        CREATE TABLE group_members (
            id bigserial PRIMARY KEY,
            group_party_id uuid NOT NULL REFERENCES parties (id),
            member_party_id uuid NOT NULL REFERENCES parties (id),
            role text NOT NULL CHECK (role IN ('trustee', 'member', 'heir')),
            share numeric(9, 8) CHECK (share > 0 AND share <= 1),
            office_id text NOT NULL,
            created_at timestamptz NOT NULL,
            CHECK (group_party_id <> member_party_id),
            UNIQUE (group_party_id, member_party_id, role)
        );
        CREATE INDEX group_members_member_index ON group_members (member_party_id);

        -- The backing document is not a foreign key: a tier above learns of the link by sync
        -- before the document store has replicated the file.
        CREATE TABLE identity_evidence (
            id uuid PRIMARY KEY,
            party_id uuid NOT NULL REFERENCES parties (id),
            kind text NOT NULL CHECK (kind IN (
                'national_id', 'passport', 'witness_statement', 'registration_certificate'
            )),
            reference text,
            witness_name text,
            document_id uuid,
            office_id text NOT NULL,
            created_at timestamptz NOT NULL,
            CHECK (kind <> 'witness_statement' OR (witness_name IS NOT NULL AND document_id IS NOT NULL)),
            CHECK (kind = 'witness_statement' OR reference IS NOT NULL)
        );
        CREATE INDEX identity_evidence_party_index ON identity_evidence (party_id);

        CREATE TRIGGER parties_no_update_or_delete BEFORE UPDATE OR DELETE ON parties
            FOR EACH ROW EXECUTE FUNCTION evidence_is_append_only();
        CREATE TRIGGER group_members_no_update_or_delete BEFORE UPDATE OR DELETE ON group_members
            FOR EACH ROW EXECUTE FUNCTION evidence_is_append_only();
        CREATE TRIGGER identity_evidence_no_update_or_delete BEFORE UPDATE OR DELETE ON identity_evidence
            FOR EACH ROW EXECUTE FUNCTION evidence_is_append_only();",
    )
    .unprepared()
    .await?;

    Ok(())
}
