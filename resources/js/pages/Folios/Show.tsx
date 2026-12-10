import { Link } from '@inertiajs/react';
import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import type { Certificate } from '@/components/certificates/certificates-panel';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const EntryForm = lazy(() => import('@/components/folios/entry-form'));
const CertificatesPanel = lazy(() => import('@/components/certificates/certificates-panel'));

const SQUARE_METRES_PER_FEDDAN = 4200.83;

type Folio = {
    id: string;
    number: string;
    parcel_id: string;
    parent_folio_id: string | null;
    parent_number: string | null;
    status: 'open' | 'closed';
    opened_at: string;
    closed_at: string | null;
    land_class: string;
    county: string;
    payam: string;
    area_m2: number;
};

type Entry = {
    id: string;
    priority: number;
    right_type: string;
    is_ownership_class: boolean;
    party_ref: string;
    party_id: string | null;
    party_name: string | null;
    status: 'live' | 'ended' | 'refused_upstream';
    registered_at: string;
    ended_at: string | null;
    starts_on: string | null;
    ends_on: string | null;
    annual_rent: number | null;
    parent_right_id: string | null;
    parent_priority: number | null;
    reason: string | null;
};

/** A lease's dates and rent, the entry it hangs from, or a caveat's reason. */
function Terms({ entry }: { entry: Entry }) {
    const { t, locale } = useI18n();
    const parts = [
        (entry.starts_on || entry.ends_on) && `${entry.starts_on ?? '…'} – ${entry.ends_on ?? '…'}`,
        entry.annual_rent !== null && `${t('folio.rent')} ${entry.annual_rent.toLocaleString(locale.lang)}`,
        entry.parent_priority !== null && `${t('folio.under_entry')} ${entry.parent_priority}`,
        entry.reason,
    ].filter(Boolean);

    return parts.length ? <span className="text-xs text-muted-foreground">{parts.join(' · ')}</span> : '—';
}

function Entries({ entries, empty }: { entries: Entry[]; empty: string }) {
    const { t, locale } = useI18n();
    const date = (value: string | null) => (value ? new Date(value).toLocaleDateString(locale.lang) : '—');
    const ended = entries.some((entry) => entry.status !== 'live');

    if (entries.length === 0) {
        return <p className="text-sm text-muted-foreground">{empty}</p>;
    }

    return (
        <Table>
            <TableHeader>
                <TableRow>
                    <TableHead className="w-16">{t('folio.entry')}</TableHead>
                    <TableHead>{t('folio.right_type')}</TableHead>
                    <TableHead>{t('folio.holder')}</TableHead>
                    <TableHead>{t('folio.terms')}</TableHead>
                    <TableHead>{t('folio.registered_at')}</TableHead>
                    {ended && <TableHead>{t('folio.ended_at')}</TableHead>}
                </TableRow>
            </TableHeader>
            <TableBody>
                {entries.map((entry) => (
                    <TableRow key={entry.id}>
                        <TableCell className="tabular-nums">{entry.priority.toLocaleString(locale.lang)}</TableCell>
                        <TableCell>
                            {t(`folio.types.${entry.right_type}`)}
                            {entry.status !== 'live' && (
                                <Badge variant="secondary" className="ms-2">
                                    {t(`folio.entry_statuses.${entry.status}`)}
                                </Badge>
                            )}
                        </TableCell>
                        <TableCell>
                            {entry.party_id ? (
                                <Link href={`/parties/${entry.party_id}`} className="hover:underline">
                                    {entry.party_name}
                                </Link>
                            ) : (
                                <span dir="ltr" className="font-mono text-xs">
                                    {entry.party_ref}
                                </span>
                            )}
                        </TableCell>
                        <TableCell className="whitespace-normal">
                            <Terms entry={entry} />
                        </TableCell>
                        <TableCell>{date(entry.registered_at)}</TableCell>
                        {ended && <TableCell>{date(entry.ended_at)}</TableCell>}
                    </TableRow>
                ))}
            </TableBody>
        </Table>
    );
}

export default function Show({
    folio,
    entries,
    canRegister,
    canIssue,
    certificates,
    lockHeld,
}: {
    folio: Folio;
    entries: Entry[];
    canRegister: boolean;
    lockHeld: boolean;
    canIssue: boolean;
    certificates: Certificate[];
}) {
    const { t, locale } = useI18n();
    const live = entries.filter((entry) => entry.status === 'live');
    const owners = live.filter((entry) => entry.is_ownership_class);
    const encumbrances = live.filter((entry) => !entry.is_ownership_class);
    const history = entries.filter((entry) => entry.status !== 'live');
    const date = (value: string) => new Date(value).toLocaleDateString(locale.lang);
    const area = (folio.area_m2 / SQUARE_METRES_PER_FEDDAN).toLocaleString(locale.lang, { maximumFractionDigits: 2 });

    return (
        <AppLayout title={`${t('folio.number')} ${folio.number}`}>
            <div className="space-y-6">
                <Card>
                    <CardHeader>
                        <CardTitle dir="ltr" className="text-start font-mono">
                            {folio.number}
                        </CardTitle>
                        <CardDescription>{t('folio.property')}</CardDescription>
                    </CardHeader>
                    <CardContent className="space-y-4">
                        {folio.status === 'closed' && (
                            <Alert>
                                <AlertDescription>{t('folio.closed_hint')}</AlertDescription>
                            </Alert>
                        )}
                        <dl className="grid grid-cols-2 gap-4 text-sm md:grid-cols-3">
                            <div>
                                <dt className="text-muted-foreground">{t('folio.parcel')}</dt>
                                <dd>
                                    <Link
                                        href={`/parcels/${folio.parcel_id}`}
                                        dir="ltr"
                                        className="font-mono text-xs text-primary hover:underline"
                                    >
                                        {folio.parcel_id.slice(0, 8)}
                                    </Link>
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('folio.location')}</dt>
                                <dd>
                                    {folio.county} / {folio.payam}
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('folio.area')}</dt>
                                <dd>
                                    {area} {t('folio.feddans')}
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('folio.status')}</dt>
                                <dd>
                                    <Badge variant={folio.status === 'open' ? 'outline' : 'secondary'}>
                                        {t(`folio.statuses.${folio.status}`)}
                                    </Badge>
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('folio.opened_at')}</dt>
                                <dd>{date(folio.opened_at)}</dd>
                            </div>
                            {folio.closed_at && (
                                <div>
                                    <dt className="text-muted-foreground">{t('folio.closed_at')}</dt>
                                    <dd>{date(folio.closed_at)}</dd>
                                </div>
                            )}
                            {folio.parent_folio_id && (
                                <div>
                                    <dt className="text-muted-foreground">{t('folio.parent')}</dt>
                                    <dd>
                                        <Link
                                            href={`/folios/${folio.parent_folio_id}`}
                                            dir="ltr"
                                            className="font-mono text-primary hover:underline"
                                        >
                                            {folio.parent_number}
                                        </Link>
                                    </dd>
                                </div>
                            )}
                            <div>
                                <dt className="text-muted-foreground">{t('folio.audit')}</dt>
                                <dd>
                                    <Link
                                        href={`/audit/parcel/${folio.parcel_id}`}
                                        className="text-primary hover:underline"
                                    >
                                        {t('folio.audit')}
                                    </Link>
                                </dd>
                            </div>
                        </dl>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('folio.proprietorship')}</CardTitle>
                        <CardDescription>{t('folio.proprietorship_hint')}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Entries entries={owners} empty={t('folio.no_owner')} />
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('folio.encumbrances')}</CardTitle>
                        <CardDescription>{t('folio.encumbrances_hint')}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Entries entries={encumbrances} empty={t('folio.no_encumbrances')} />
                    </CardContent>
                </Card>

                {history.length > 0 && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('folio.history')}</CardTitle>
                            <CardDescription>{t('folio.history_hint')}</CardDescription>
                        </CardHeader>
                        <CardContent>
                            <Entries entries={history} empty="" />
                        </CardContent>
                    </Card>
                )}

                {(canIssue || certificates.length > 0) && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('certificate.title')}</CardTitle>
                            <CardDescription>{t('certificate.hint')}</CardDescription>
                        </CardHeader>
                        <CardContent>
                            <Suspense fallback={<Skeleton className="h-24 w-full" />}>
                                <CertificatesPanel folioId={folio.id} certificates={certificates} canIssue={canIssue} />
                            </Suspense>
                        </CardContent>
                    </Card>
                )}

                {canRegister && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('folio.register')}</CardTitle>
                            <CardDescription>{t('folio.register_hint')}</CardDescription>
                        </CardHeader>
                        <CardContent>
                            {lockHeld ? (
                                <Suspense fallback={<Skeleton className="h-24 w-full" />}>
                                    <EntryForm parcelId={folio.parcel_id} live={live} />
                                </Suspense>
                            ) : (
                                <p className="text-sm text-muted-foreground">
                                    {t('folio.lock_needed')}{' '}
                                    <Link href="/parcel-locks" className="text-primary hover:underline">
                                        {t('nav.parcel_locks')}
                                    </Link>
                                </p>
                            )}
                        </CardContent>
                    </Card>
                )}
            </div>
        </AppLayout>
    );
}
