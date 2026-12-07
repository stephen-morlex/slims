use laravel::db::AnyTransaction;

/// The deadline engine (B5.6): statutory periods on a case, reminder and breach marks on step
/// deadlines, and the alerts sent to officers. Period lengths are rule set parameters, added here to
/// every existing rule set at the starting values they stood at before this item.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE case_deadlines (
            id bigserial PRIMARY KEY,
            case_id uuid NOT NULL REFERENCES cases (id),
            period text NOT NULL,
            kind text NOT NULL CHECK (kind IN ('window', 'duty')),
            starts_at timestamptz NOT NULL,
            due_at timestamptz NOT NULL,
            rule_set_version integer NOT NULL,
            started_by bigint REFERENCES users (id),
            created_at timestamptz NOT NULL,
            reminded_at timestamptz,
            closed_at timestamptz,
            breached_at timestamptz,
            escalated_at timestamptz,
            met_at timestamptz,
            met_by bigint REFERENCES users (id),
            met_note text,
            CHECK (due_at > starts_at),
            CHECK ((met_at IS NULL) = (met_by IS NULL)),
            CHECK (kind = 'duty' OR (met_at IS NULL AND breached_at IS NULL)),
            CHECK (kind = 'window' OR closed_at IS NULL)
        );
        CREATE INDEX case_deadlines_case_id_index ON case_deadlines (case_id);
        CREATE INDEX case_deadlines_open_due_at_index ON case_deadlines (due_at) WHERE met_at IS NULL;

        ALTER TABLE case_steps
            ADD COLUMN reminded_at timestamptz,
            ADD COLUMN breached_at timestamptz,
            ADD COLUMN escalated_at timestamptz;

        CREATE TABLE deadline_alerts (
            id bigserial PRIMARY KEY,
            user_id bigint NOT NULL REFERENCES users (id),
            case_id uuid NOT NULL REFERENCES cases (id),
            case_step_id bigint REFERENCES case_steps (id),
            case_deadline_id bigint REFERENCES case_deadlines (id),
            kind text NOT NULL CHECK (kind IN ('reminder', 'closed', 'breach', 'escalation')),
            subject text NOT NULL,
            due_at timestamptz NOT NULL,
            created_at timestamptz NOT NULL,
            read_at timestamptz,
            CHECK ((case_step_id IS NULL) <> (case_deadline_id IS NULL))
        );
        CREATE INDEX deadline_alerts_user_id_index ON deadline_alerts (user_id, read_at);

        INSERT INTO rule_parameters (rule_set_id, key, value)
            SELECT rule_sets.id, parameter.key, parameter.value
            FROM rule_sets, (VALUES
                ('deadline_reminder_days', 3),
                ('deadline_escalation_days', 7),
                ('period_public_display_days', 30),
                ('period_allocation_notice_days', 30),
                ('period_occupant_notice_days', 7),
                ('period_written_notice_months', 1),
                ('period_lease_remedy_days', 30),
                ('period_appeal_months', 12),
                ('period_irregular_allocation_months', 12),
                ('period_compensation_payment_days', 60)
            ) AS parameter (key, value)
        ON CONFLICT (rule_set_id, key) DO NOTHING;",
    )
    .unprepared()
    .await?;

    Ok(())
}
