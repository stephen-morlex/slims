import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { type Plan, StatusBadge } from '@/components/zoning/status-badge';
import { useI18n } from '@/lib/i18n';

const DecideForm = lazy(() => import('@/components/zoning/decide-form'));

type Zone = { id: number; land_use: string; label: string; area_m2: number; boundary_wkt: string };

const SQUARE_METRES_PER_FEDDAN = 4200.83;

const COLOURS = ['--chart-1', '--chart-2', '--chart-3', '--chart-4', '--chart-5'];

/** Every polygon ring's outer boundary in a WKT polygon or multipolygon, as [x, y] pairs. */
function rings(wkt: string): [number, number][][] {
    return [...wkt.matchAll(/\(\(([^()]*)\)/g)].map((match) =>
        match[1]
            .split(',')
            .map((pair) => pair.trim().split(/\s+/).map(Number) as [number, number])
            .filter(([x, y]) => Number.isFinite(x) && Number.isFinite(y)),
    );
}

/** The plan's zones in one small map, one colour per land use. */
function ZoneMap({ zones }: { zones: Zone[] }) {
    const shapes = zones.map((zone) => rings(zone.boundary_wkt));
    const points = shapes.flat(2);
    if (points.length === 0) {
        return null;
    }
    const xs = points.map(([x]) => x);
    const ys = points.map(([, y]) => y);
    const [minX, minY] = [Math.min(...xs), Math.min(...ys)];
    const span = Math.max(Math.max(...xs) - minX, Math.max(...ys) - minY) || 1;
    const scale = (value: number, min: number) => ((value - min) / span) * 180 + 10;
    const uses = [...new Set(zones.map((zone) => zone.land_use))];

    return (
        <svg viewBox="0 0 200 200" className="h-56 w-56 shrink-0 rounded-md border bg-muted/30">
            {shapes.map((polygons, index) =>
                polygons.map((ring, part) => {
                    const colour = `var(${COLOURS[uses.indexOf(zones[index].land_use) % COLOURS.length]})`;
                    return (
                        <polygon
                            key={`${zones[index].id}-${part}`}
                            points={ring.map(([x, y]) => `${scale(x, minX)},${200 - scale(y, minY)}`).join(' ')}
                            fill={colour}
                            fillOpacity={0.35}
                            stroke={colour}
                            strokeWidth={1.5}
                        >
                            <title>{zones[index].label}</title>
                        </polygon>
                    );
                }),
            )}
        </svg>
    );
}

export default function Show({ plan, zones, canDecide }: { plan: Plan; zones: Zone[]; canDecide: boolean }) {
    const { t, locale } = useI18n();
    const area = (squareMetres: number) =>
        `${(squareMetres / SQUARE_METRES_PER_FEDDAN).toLocaleString(locale.lang, { maximumFractionDigits: 1 })} ${t('parcel.feddans')}`;

    return (
        <AppLayout title={plan.name}>
            <div className="space-y-6">
                <Card>
                    <CardHeader>
                        <CardTitle>{t('zoning.details')}</CardTitle>
                        <CardDescription dir="ltr" className="text-start font-mono text-xs">
                            {plan.id}
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-6 sm:flex-row">
                        <ZoneMap zones={zones} />
                        <dl className="grid flex-1 grid-cols-2 gap-4 text-sm">
                            <div>
                                <dt className="text-muted-foreground">{t('zoning.state')}</dt>
                                <dd dir="ltr" className="text-start font-mono text-xs">
                                    {plan.jurisdiction_path}
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('zoning.status')}</dt>
                                <dd>
                                    <StatusBadge plan={plan} />
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('zoning.effective_from')}</dt>
                                <dd dir="ltr" className="text-start tabular-nums">
                                    {plan.effective_from}
                                </dd>
                            </div>
                            <div>
                                <dt className="text-muted-foreground">{t('zoning.gazette_ref')}</dt>
                                <dd>{plan.gazette_ref}</dd>
                            </div>
                        </dl>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('zoning.zones')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t('zoning.label')}</TableHead>
                                    <TableHead>{t('zoning.land_use')}</TableHead>
                                    <TableHead>{t('zoning.area')}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {zones.map((zone) => (
                                    <TableRow key={zone.id}>
                                        <TableCell>{zone.label}</TableCell>
                                        <TableCell>{t(`zoning.land_uses.${zone.land_use}`)}</TableCell>
                                        <TableCell className="tabular-nums">{area(zone.area_m2)}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    </CardContent>
                </Card>

                {canDecide && plan.status === 'proposed' && plan.decision_id && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('zoning.decide')}</CardTitle>
                            <CardDescription>{t('zoning.decide_hint')}</CardDescription>
                        </CardHeader>
                        <CardContent>
                            <Suspense fallback={<Skeleton className="h-40 w-full" />}>
                                <DecideForm decisionId={plan.decision_id} />
                            </Suspense>
                        </CardContent>
                    </Card>
                )}
            </div>
        </AppLayout>
    );
}
