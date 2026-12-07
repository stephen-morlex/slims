use laravel::db::AnyTransaction;

/// Case type definitions as data (B5.2): each version of a type lists its steps in order, the roles that
/// may close each, its deadline and the land-rules guards it must pass. A case keeps the version it
/// opened under; each closed step records its guard outcomes and the rule set version they used.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE case_types (
            code text NOT NULL,
            version integer NOT NULL CHECK (version > 0),
            name_en text NOT NULL,
            name_ar text NOT NULL,
            officers text[] NOT NULL CHECK (cardinality(officers) > 0),
            approvers text[] NOT NULL CHECK (cardinality(approvers) > 0),
            created_at timestamptz NOT NULL DEFAULT now(),
            PRIMARY KEY (code, version)
        );

        CREATE TABLE case_type_steps (
            code text NOT NULL,
            version integer NOT NULL,
            position integer NOT NULL CHECK (position > 0),
            step text NOT NULL,
            roles text[] NOT NULL CHECK (cardinality(roles) > 0),
            deadline_days integer NOT NULL CHECK (deadline_days > 0),
            guards text[] NOT NULL DEFAULT '{}' CHECK (guards <@ ARRAY[
                'area_threshold', 'no_live_ownership', 'one_live_ownership', 'two_person', 'no_conflict_declared', 'protected_layer_clear'
            ]),
            PRIMARY KEY (code, version, position),
            UNIQUE (code, version, step),
            FOREIGN KEY (code, version) REFERENCES case_types (code, version)
        );

        INSERT INTO case_types (code, version, name_en, name_ar, officers, approvers) VALUES
            ('sporadic_registration', 1, 'Sporadic registration', 'تسجيل فردي', '{CLA,REG}', '{REG}'),
            ('transfer', 1, 'Transfer', 'نقل ملكية', '{CLA,REG}', '{REG}'),
            ('allocation', 1, 'Allocation', 'تخصيص', '{CLA,SMA}', '{SMA}'),
            ('spatial_conflict', 1, 'Spatial conflict', 'تعارض مكاني', '{SUR}', '{SUR}'),
            ('correction', 1, 'Correction', 'تصحيح', '{REG}', '{REG}');

        INSERT INTO case_type_steps (code, version, position, step, roles, deadline_days, guards) VALUES
            ('sporadic_registration', 1, 1, 'intake', '{CLA,REG}', 30, '{}'),
            ('sporadic_registration', 1, 2, 'verification', '{CLA,REG}', 30,
                '{protected_layer_clear,no_live_ownership}'),
            ('sporadic_registration', 1, 3, 'decision', '{CLA,REG}', 30, '{no_conflict_declared}'),
            ('transfer', 1, 1, 'application', '{CLA,REG}', 14, '{}'),
            ('transfer', 1, 2, 'verification', '{REG}', 30, '{one_live_ownership,two_person}'),
            ('transfer', 1, 3, 'decision', '{CLA,REG}', 14, '{no_conflict_declared}'),
            ('allocation', 1, 1, 'application', '{CLA,SMA}', 30, '{}'),
            ('allocation', 1, 2, 'assessment', '{CLA,SMA}', 30, '{protected_layer_clear,no_live_ownership,area_threshold}'),
            ('allocation', 1, 3, 'decision', '{SMA}', 30, '{two_person,no_conflict_declared}'),
            ('spatial_conflict', 1, 1, 'review', '{SUR}', 14, '{}'),
            ('spatial_conflict', 1, 2, 'decision', '{SUR}', 14, '{no_conflict_declared}'),
            ('correction', 1, 1, 'review', '{REG}', 14, '{}'),
            ('correction', 1, 2, 'decision', '{REG}', 14, '{two_person,no_conflict_declared}');

        ALTER TABLE cases ADD COLUMN case_type_version integer NOT NULL DEFAULT 1;
        ALTER TABLE cases ALTER COLUMN case_type_version DROP DEFAULT;
        ALTER TABLE cases ADD FOREIGN KEY (case_type, case_type_version) REFERENCES case_types (code, version);

        ALTER TABLE case_steps ADD COLUMN guard_outcomes jsonb, ADD COLUMN rule_set_version integer;",
    )
    .unprepared()
    .await?;

    Ok(())
}
