use laravel::prelude::*;
use laravel::view::View;

use crate::actions::certificates;
use crate::actions::documents::Integrity;
use crate::support::locale;

/// What a certificate's QR code opens: anyone may check that it is genuine and still current
/// (BR-REG-10, US-CIT-04). Only what is printed on the certificate itself is shown, on a plain
/// page with no script so it opens quickly on a phone.
pub async fn show(Params(token): Params<String>, request: Request) -> laravel::Result<View> {
    let locale = locale::current(&request);
    let page = |status: &str, certificate: serde_json::Value| {
        view(
            "certificates.verify",
            data! {
                lang => locale.code(),
                dir => locale.dir(),
                t => locale.dictionary(),
                status => status,
                certificate => certificate,
            },
        )
    };

    let Some(certificate) = certificates::find_by_token(&token).await? else {
        return Ok(page("unknown", serde_json::Value::Null));
    };
    let record = certificates::record(&certificate)
        .await?
        .filter(|(_, integrity)| *integrity == Integrity::Intact);
    let Some((record, _)) = record else {
        return Ok(page("altered", serde_json::json!({ "number": certificate.number })));
    };
    let status = serde_json::to_value(certificates::status(&certificate).await?)?;

    Ok(page(
        status.as_str().unwrap_or("unknown"),
        serde_json::json!({
            "number": record.number,
            "copy": record.copy,
            "kind": record.kind,
            "issued_at": record.issued_at,
            "folio_number": record.folio_number,
            "county": record.county,
            "payam": record.payam,
            "holders": record.holders.iter().map(|line| &line.holder).collect::<Vec<_>>(),
            "encumbrances": record.encumbrances.len(),
        }),
    ))
}
