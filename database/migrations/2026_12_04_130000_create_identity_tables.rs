use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "ALTER TABLE users
            ADD COLUMN phone text,
            ADD COLUMN last_active_at timestamptz,
            ADD COLUMN disabled_at timestamptz,
            ADD COLUMN disabled_reason text;

        CREATE TABLE admin_units (
            path text PRIMARY KEY,
            level text NOT NULL CHECK (level IN ('state', 'county', 'payam', 'boma')),
            name text NOT NULL,
            parent_path text REFERENCES admin_units (path)
        );

        CREATE TABLE roles (
            code text PRIMARY KEY,
            name text NOT NULL,
            scope text NOT NULL CHECK (scope IN ('own', 'boma', 'payam', 'county', 'state', 'national', 'project')),
            is_business boolean NOT NULL
        );

        INSERT INTO roles (code, name, scope, is_business) VALUES
            ('CIT', 'Citizen or applicant', 'own', true),
            ('INV', 'Investor', 'own', true),
            ('TA', 'Traditional Authority', 'boma', true),
            ('PLC', 'Payam Land Council clerk or member', 'payam', true),
            ('CLA', 'County Land Authority officer or member', 'county', true),
            ('SUR', 'Surveyor', 'county', true),
            ('INS', 'Inspector or enforcement officer', 'county', true),
            ('REG', 'State registrar', 'state', true),
            ('SMA', 'State Ministry approver', 'state', true),
            ('IA', 'Investment Authority officer', 'state', true),
            ('CC', 'Compensation Committee member', 'project', true),
            ('LC', 'Land Commission officer', 'national', true),
            ('CRT', 'Court liaison', 'state', true),
            ('AUD', 'Auditor or oversight observer', 'national', false),
            ('ADM', 'System administrator', 'national', false);

        CREATE TABLE role_assignments (
            id bigserial PRIMARY KEY,
            user_id bigint NOT NULL REFERENCES users (id),
            role_code text NOT NULL REFERENCES roles (code),
            jurisdiction_path text REFERENCES admin_units (path),
            granted_by bigint NOT NULL REFERENCES users (id),
            granted_at timestamptz NOT NULL,
            revoked_by bigint REFERENCES users (id),
            revoked_at timestamptz
        );
        CREATE UNIQUE INDEX role_assignments_one_active
            ON role_assignments (user_id, role_code, coalesce(jurisdiction_path, ''))
            WHERE revoked_at IS NULL;

        CREATE TABLE login_codes (
            id bigserial PRIMARY KEY,
            user_id bigint NOT NULL REFERENCES users (id),
            code_hash text NOT NULL,
            attempts integer NOT NULL DEFAULT 0,
            expires_at timestamptz NOT NULL,
            used_at timestamptz
        );
        CREATE INDEX login_codes_user_id_index ON login_codes (user_id);

        CREATE TABLE coi_declarations (
            id bigserial PRIMARY KEY,
            user_id bigint NOT NULL REFERENCES users (id),
            case_ref text NOT NULL,
            party_ref text,
            reason text NOT NULL,
            declared_at timestamptz NOT NULL,
            UNIQUE (user_id, case_ref)
        );

        CREATE TABLE decisions (
            id uuid PRIMARY KEY,
            action text NOT NULL,
            subject_ref text NOT NULL,
            jurisdiction_path text REFERENCES admin_units (path),
            proposed_by bigint NOT NULL REFERENCES users (id),
            proposed_at timestamptz NOT NULL,
            proposal_reasons text NOT NULL,
            decided_by bigint REFERENCES users (id),
            decided_at timestamptz,
            outcome text CHECK (outcome IN ('approved', 'rejected')),
            reasons text,
            rule_set_version integer,
            CHECK (decided_by IS NULL OR decided_by <> proposed_by),
            CHECK ((decided_by IS NULL) = (outcome IS NULL))
        );
        CREATE INDEX decisions_subject_ref_index ON decisions (subject_ref);",
    )
    .unprepared()
    .await?;

    Ok(())
}
