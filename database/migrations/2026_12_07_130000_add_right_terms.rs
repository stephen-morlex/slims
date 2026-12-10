use laravel::db::AnyTransaction;

/// Terms of rights beyond ownership (B4.5): the dates a lease, sublease, usufruct, easement or caveat
/// runs, a lease's annual rent, the right an entry hangs from (a sublease's head lease or usufruct, the
/// right a mortgage encumbers) and a caveat's reason. A caveat's `ends_on` is its expiry.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "ALTER TABLE rights
            ADD COLUMN starts_on date,
            ADD COLUMN ends_on date,
            ADD COLUMN annual_rent numeric(14, 2) CHECK (annual_rent >= 0),
            ADD COLUMN parent_right_id uuid REFERENCES rights (id),
            ADD COLUMN reason text,
            ADD CONSTRAINT rights_term_order CHECK (ends_on IS NULL OR starts_on IS NULL OR ends_on > starts_on);
        CREATE INDEX rights_parent_right_id_index ON rights (parent_right_id);",
    )
    .unprepared()
    .await?;

    Ok(())
}
