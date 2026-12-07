use laravel::db::AnyTransaction;

/// Consultations (B5.3): the notice that calls a community meeting on a case, the meeting's attendance
/// by role and gender, its minutes, the signatures or thumbprints on them, and the objections raised.
/// Objections carry a case so public notices (B5.4) can log theirs in the same table. Allocation gains
/// a consultation step whose guard needs a closed consultation (s.41, BR-ALC-02).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE consultations (
            id bigserial PRIMARY KEY,
            case_id uuid NOT NULL REFERENCES cases (id),
            step text NOT NULL,
            agenda text NOT NULL,
            place text NOT NULL,
            planned_on date NOT NULL,
            notice_given_on date NOT NULL,
            notice_methods text[] NOT NULL CHECK (
                cardinality(notice_methods) > 0
                AND notice_methods <@ ARRAY['board', 'radio', 'announcement', 'place_of_worship', 'letter', 'sms']
            ),
            notice_text text NOT NULL,
            notice_deadline_id bigint NOT NULL REFERENCES case_deadlines (id),
            scheduled_by bigint NOT NULL REFERENCES users (id),
            scheduled_at timestamptz NOT NULL,
            held_on date,
            chaired_by text,
            minutes text,
            recorded_by bigint REFERENCES users (id),
            recorded_at timestamptz,
            closed_by bigint REFERENCES users (id),
            closed_at timestamptz,
            CHECK (planned_on >= notice_given_on),
            CHECK ((held_on IS NULL) = (recorded_at IS NULL)),
            CHECK (held_on IS NULL OR held_on >= notice_given_on),
            CHECK (closed_at IS NULL OR held_on IS NOT NULL)
        );
        CREATE INDEX consultations_case_id_index ON consultations (case_id);
        CREATE UNIQUE INDEX consultations_one_open_per_case ON consultations (case_id) WHERE closed_at IS NULL;

        CREATE TABLE consultation_attendance (
            consultation_id bigint NOT NULL REFERENCES consultations (id),
            role text NOT NULL,
            women integer NOT NULL CHECK (women >= 0),
            men integer NOT NULL CHECK (men >= 0),
            PRIMARY KEY (consultation_id, role)
        );

        CREATE TABLE consultation_signatories (
            id bigserial PRIMARY KEY,
            consultation_id bigint NOT NULL REFERENCES consultations (id),
            name text NOT NULL,
            role text NOT NULL,
            gender text NOT NULL CHECK (gender IN ('female', 'male')),
            mark text NOT NULL CHECK (mark IN ('signature', 'thumbprint')),
            witnessed_by text,
            recorded_by bigint NOT NULL REFERENCES users (id),
            recorded_at timestamptz NOT NULL,
            CHECK (mark = 'signature' OR witnessed_by IS NOT NULL)
        );
        CREATE INDEX consultation_signatories_consultation_id_index ON consultation_signatories (consultation_id);

        CREATE TABLE objections (
            id bigserial PRIMARY KEY,
            case_id uuid NOT NULL REFERENCES cases (id),
            consultation_id bigint REFERENCES consultations (id),
            objector_name text NOT NULL,
            objector_gender text NOT NULL CHECK (objector_gender IN ('female', 'male')),
            grounds text NOT NULL,
            raised_on date NOT NULL,
            recorded_by bigint NOT NULL REFERENCES users (id),
            recorded_at timestamptz NOT NULL,
            outcome text CHECK (outcome IN ('answered', 'withdrawn', 'upheld', 'referred')),
            response text,
            responded_by bigint REFERENCES users (id),
            responded_at timestamptz,
            CHECK ((outcome IS NULL) = (responded_at IS NULL)),
            CHECK ((outcome IS NULL) = (response IS NULL))
        );
        CREATE INDEX objections_case_id_index ON objections (case_id);
        CREATE INDEX objections_consultation_id_index ON objections (consultation_id);

        INSERT INTO rule_parameters (rule_set_id, key, value)
            SELECT id, 'period_consultation_notice_days', 7 FROM rule_sets
        ON CONFLICT (rule_set_id, key) DO NOTHING;

        ALTER TABLE case_type_steps DROP CONSTRAINT case_type_steps_guards_check;
        ALTER TABLE case_type_steps ADD CONSTRAINT case_type_steps_guards_check CHECK (guards <@ ARRAY[
            'area_threshold', 'no_live_ownership', 'one_live_ownership', 'two_person', 'no_conflict_declared',
            'protected_layer_clear', 'consultation_held'
        ]);

        INSERT INTO case_types (code, version, name_en, name_ar, officers, approvers) VALUES
            ('allocation', 2, 'Allocation', 'تخصيص', '{CLA,SMA}', '{SMA}');
        INSERT INTO case_type_steps (code, version, position, step, roles, deadline_days, guards) VALUES
            ('allocation', 2, 1, 'application', '{CLA,SMA}', 30, '{}'),
            ('allocation', 2, 2, 'assessment', '{CLA,SMA}', 30, '{protected_layer_clear,no_live_ownership,area_threshold}'),
            ('allocation', 2, 3, 'consultation', '{CLA,SMA}', 30, '{consultation_held}'),
            ('allocation', 2, 4, 'decision', '{SMA}', 30, '{two_person,no_conflict_declared}');",
    )
    .unprepared()
    .await?;

    Ok(())
}
