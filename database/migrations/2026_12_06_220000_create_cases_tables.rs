use laravel::db::AnyTransaction;

/// The generic case (B5.1): every procedure is a case of some type moving through steps, each with
/// an assignee and a deadline, and closed only by a two-person decision recorded in `decisions`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE SEQUENCE case_numbers;

        CREATE TABLE cases (
            id uuid PRIMARY KEY,
            number text NOT NULL UNIQUE,
            case_type text NOT NULL,
            jurisdiction_path text NOT NULL REFERENCES admin_units (path),
            parcel_id uuid REFERENCES parcels (id),
            applicant_ref text,
            summary text NOT NULL,
            status text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'closed')),
            current_step text NOT NULL,
            assignee_id bigint REFERENCES users (id),
            due_at timestamptz NOT NULL,
            rule_set_version integer NOT NULL,
            opened_by bigint NOT NULL REFERENCES users (id),
            opened_at timestamptz NOT NULL,
            proposed_outcome text CHECK (proposed_outcome IN ('granted', 'refused')),
            decision_id uuid REFERENCES decisions (id),
            decision text CHECK (decision IN ('granted', 'refused')),
            closed_at timestamptz,
            CHECK ((status = 'closed') = (decision IS NOT NULL)),
            CHECK ((proposed_outcome IS NULL) = (decision_id IS NULL))
        );
        CREATE INDEX cases_jurisdiction_path_index ON cases (jurisdiction_path);
        CREATE INDEX cases_open_due_at_index ON cases (due_at) WHERE status = 'open';

        CREATE TABLE case_steps (
            id bigserial PRIMARY KEY,
            case_id uuid NOT NULL REFERENCES cases (id),
            step text NOT NULL,
            assignee_id bigint REFERENCES users (id),
            entered_at timestamptz NOT NULL,
            due_at timestamptz NOT NULL,
            completed_by bigint REFERENCES users (id),
            completed_at timestamptz,
            note text,
            CHECK ((completed_by IS NULL) = (completed_at IS NULL))
        );
        CREATE UNIQUE INDEX case_steps_one_open ON case_steps (case_id) WHERE completed_at IS NULL;",
    )
    .unprepared()
    .await?;

    Ok(())
}
