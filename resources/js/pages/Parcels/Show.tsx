import { Link } from '@inertiajs/react';
import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const UpgradeForm = lazy(() => import('@/components/parcels/upgrade-form'));
const EntryForm = lazy(() => import('@/components/folios/entry-form'));

type Parcel = {
    id: string;
    land_class: string;
    county: string;
    payam: string;
    status: 'recorded' | 'in_conflict';
    version: number;
    survey_method: string;
    accuracy_m: number | null;
    area_m2: number;
};

type Version = {
    version: number;
    survey_method: string;
    accuracy_m: number | null;
    area_m2: number;
    reason: string;
    surveyor_ref: string | null;
    boundary_wkt: string;
    created_at: string;
};

const SQUARE_METRES_PER_FEDDAN = 4200.83;

/** The outer ring of a WKT polygon as [x, y] pairs. */
function ring(wkt: string): [number, number][] {
    const inner = /\(\(([^)]*)\)/.exec(wkt)?.[1] ?? '';
    return inner
        .split(',')
        .map((pair) => pair.trim().split(/\s+/).map(Number) as [number, number])
        .filter(([x, y]) => Number.isFinite(x) && Number.isFinite(y));
}

/** Each version's outline in one small map, the current one solid and older ones dashed. */
function Outlines({ versions }: { versions: Version[] }) {
    const rings = versions.map((version) => ring(version.boundary_wkt));
    const points = rings.flat();
    if (points.length === 0) {
        return null;
    }
    const xs = points.map(([x]) => x);
    const ys = points.map(([, y]) => y);
    const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const span = Math.max(maxX - minX, maxY - minY) || 1;
    const scale = (value: number, min: number) => ((value - min) / span) * 180 + 10;

    return (
        <svg viewBox="0 0 200 200" className="h-48 w-48 shrink-0 rounded-md border bg-muted/30">
            {rings.map((points, index) => (
                <polygon
                    key={versions[index].version}
                    points={points.map(([x, y]) => `${scale(x, minX)},${200 - scale(y, minY)}`).join(' ')}
                    fill={index === 0 ? 'var(--color-primary)' : 'none'}
                    fillOpacity={index === 0 ? 0.15 : 0}
                    stroke={index === 0 ? 'var(--color-primary)' : 'var(--color-muted-foreground)'}
                    strokeDasharray={index === 0 ? undefined : '4 3'}
                    strokeWidth={1.5}
                />
            ))}
        </svg>
    );
}

export default function Show({
    parcel,
    versions,
    canSurvey,
    folioId,
    canRegister,
    lockHeld,
}: {
    parcel: Parcel;
    versions: Version[];
    canSurvey: boolean;
    folioId: string | null;
    canRegister: boolean;
    lockHeld: boolean;
}) {
    const { t, locale } = useI18n();
    const method = (value: string) => t(`parcel.methods.${value}`);
    const accuracy = (value: number | null) =>
        value === null ? t('parcel.unknown') : `±${value.toLocaleString(locale.lang)} ${t('parcel.metres')}`;
    const area = (squareMetres: number) =>
        `${(squareMetres / SQUARE_METRES_PER_FEDDAN).toLocaleString(locale.lang, { maximumFractionDigits: 2 })} ${t('parcel.feddans')}`;

    return (
        <AppLayout title={`${t('parcel.title')} ${parcel.id.slice(0, 8)}`}>
            <div className="space-y-6">
                <Card>
                    <CardHeader className="flex flex-row items-start justify-between gap-4">
                        <div className="space-y-1.5">
                            <CardTitle>{t('parcel.details')}</CardTitle>
                            <CardDescription dir="ltr" className="text-start font-mono text-xs">
                                {parcel.id}
                            </CardDescription>
                        </div>
                        <Button variant="outline" size="sm" render={<Link href={`/map?parcel=${parcel.id}`} />}>
                            {t('map.view_on_map')}
                        </Button>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-6 sm:flex-row">
                        <Outlines versions={versions} />
                        <dl className="grid flex-1 grid-cols-2 gap-4 text-sm">
                            <div>
                                <dt className="text-muted-foreground">{t('parcel.location')}</dt>
                                <dd>
                                    {parcel.county} / {parcel.payam}
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('parcel.status')}</dt>
                                <dd>
                                    <Badge variant={parcel.status === 'in_conflict' ? 'destructive' : 'outline'}>
                                        {t(`parcel.${parcel.status}`)}
                                    </Badge>
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('parcel.method')}</dt>
                                <dd>{method(parcel.survey_method)}</dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('parcel.accuracy')}</dt>
                                <dd>{accuracy(parcel.accuracy_m)}</dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('parcel.area')}</dt>
                                <dd>{area(parcel.area_m2)}</dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('parcel.version')}</dt>
                                <dd className="tabular-nums">{parcel.version}</dd>
                            </div>
                        </dl>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-4">
                        <div className="space-y-1.5">
                            <CardTitle>{t('folio.number')}</CardTitle>
                            {!folioId && <CardDescription>{t('folio.no_folio')}</CardDescription>}
                        </div>
                        {folioId && (
                            <Button variant="outline" render={<Link href={`/folios/${folioId}`} />}>
                                {t('folio.open_folio')}
                            </Button>
                        )}
                    </CardHeader>
                    {!folioId && canRegister && (
                        <CardContent>
                            {lockHeld ? (
                                <Suspense fallback={<Skeleton className="h-24 w-full" />}>
                                    <EntryForm parcelId={parcel.id} />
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
                    )}
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('parcel.versions')}</CardTitle>
                        <CardDescription>{t('parcel.versions_hint')}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t('parcel.version')}</TableHead>
                                    <TableHead>{t('parcel.method')}</TableHead>
                                    <TableHead>{t('parcel.accuracy')}</TableHead>
                                    <TableHead>{t('parcel.area')}</TableHead>
                                    <TableHead>{t('parcel.reason')}</TableHead>
                                    <TableHead>{t('parcel.recorded_at')}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {versions.map((version) => (
                                    <TableRow key={version.version}>
                                        <TableCell className="tabular-nums">{version.version}</TableCell>
                                        <TableCell>{method(version.survey_method)}</TableCell>
                                        <TableCell>{accuracy(version.accuracy_m)}</TableCell>
                                        <TableCell>{area(version.area_m2)}</TableCell>
                                        <TableCell className="max-w-xs whitespace-normal">{version.reason}</TableCell>
                                        <TableCell>
                                            {new Date(version.created_at).toLocaleString(locale.lang)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </CardContent>
                </Card>

                {canSurvey && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('parcel.upgrade')}</CardTitle>
                            <CardDescription>{t('parcel.upgrade_hint')}</CardDescription>
                        </CardHeader>
                        <CardContent>
                            <Suspense fallback={<Skeleton className="h-64 w-full" />}>
                                <UpgradeForm parcelId={parcel.id} />
                            </Suspense>
                        </CardContent>
                    </Card>
                )}
            </div>
        </AppLayout>
    );
}
