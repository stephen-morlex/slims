use laravel::prelude::*;
use laravel::view::{Html, View};

use crate::actions::documents::Integrity;
use crate::actions::{access, certificates};
use crate::models::User;
use crate::support::locale;

const SQUARE_METRES_PER_FEDDAN: f64 = 4200.83;

/// A certificate as it was printed, for printing and reprinting (US-REG-02). A plain page with no
/// app shell or script, so it prints alone and adds nothing to the app's page budget.
pub async fn show(
    user: Authenticated<User>,
    Params(certificate_id): Params<String>,
    request: Request,
) -> laravel::Result<View> {
    if !access::reads_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(certificate) = certificates::find(&certificate_id).await? else {
        return Err(laravel::abort(404));
    };
    let Some((record, integrity)) = certificates::record(&certificate).await? else {
        return Err(laravel::abort(404));
    };
    let locale = locale::current(&request);
    let qr = Html::raw(certificates::qr_svg(&record.verification_url)?);

    Ok(view(
        "certificates.show",
        data! {
            lang => locale.code(),
            dir => locale.dir(),
            t => locale.dictionary(),
            status => certificates::status(&certificate).await?,
            intact => integrity == Integrity::Intact,
            feddans => format!("{:.2}", record.area_m2 / SQUARE_METRES_PER_FEDDAN),
            certificate => &certificate,
            record => &record,
        },
    )
    .with_html("qr", qr))
}
