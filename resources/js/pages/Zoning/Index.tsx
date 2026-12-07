import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import AppLayout from '@/components/AppLayout';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { type Plan, StatusBadge } from '@/components/zoning/status-badge';
import { useI18n } from '@/lib/i18n';

type Zoning = {
    plan_id: string;
    plan_name: string;
    effective_from: string;
    land_use: string;
    label: string;
    overlap_m2: number;
};

export default function Index({
    plans,
    check,
    zoning,
    canPropose,
}: {
    plans: Plan[];
    check: { parcel: string | null; on: string };
    zoning: Zoning[] | null;
    canPropose: boolean;
}) {
    const { t, locale } = useI18n();
    const [parcel, setParcel] = useState(check.parcel ?? '');
    const [on, setOn] = useState(check.on);

    function lookUp(event: FormEvent) {
        event.preventDefault();
        router.get('/zoning-plans', { parcel, on }, { preserveState: true, preserveScroll: true });
    }

    return (
        <AppLayout title={t('zoning.title')}>
            <div className="space-y-6">
                <p className="text-sm text-muted-foreground">{t('zoning.hint')}</p>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('zoning.check')}</CardTitle>
                        <CardDescription>{t('zoning.check_hint')}</CardDescription>
                    </CardHeader>
                    <CardContent className="space-y-4">
                        <form onSubmit={lookUp} className="flex flex-wrap items-end gap-4">
                            <div className="min-w-72 flex-1 space-y-2">
                                <Label htmlFor="parcel">{t('zoning.parcel')}</Label>
                                <Input
                                    id="parcel"
                                    dir="ltr"
                                    className="font-mono text-xs"
                                    value={parcel}
                                    onChange={(event) => setParcel(event.target.value)}
                                    required
                                />
                            </div>
                            <div className="space-y-2">
                                <Label htmlFor="on">{t('zoning.on')}</Label>
                                <Input
                                    id="on"
                                    type="date"
                                    dir="ltr"
                                    value={on}
                                    onChange={(event) => setOn(event.target.value)}
                                    required
                                />
                            </div>
                            <Button type="submit">{t('zoning.look_up')}</Button>
                        </form>

                        {zoning &&
                            (zoning.length === 0 ? (
                                <p className="text-sm text-muted-foreground">{t('zoning.none')}</p>
                            ) : (
                                <Table>
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead>{t('zoning.land_use')}</TableHead>
                                            <TableHead>{t('zoning.label')}</TableHead>
                                            <TableHead>{t('zoning.plan')}</TableHead>
                                            <TableHead>{t('zoning.overlap')}</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {zoning.map((zone) => (
                                            <TableRow key={`${zone.plan_id}-${zone.label}`}>
                                                <TableCell>{t(`zoning.land_uses.${zone.land_use}`)}</TableCell>
                                                <TableCell>{zone.label}</TableCell>
                                                <TableCell>
                                                    <Link href={`/zoning-plans/${zone.plan_id}`} className="underline">
                                                        {zone.plan_name}
                                                    </Link>
                                                </TableCell>
                                                <TableCell className="tabular-nums">
                                                    {Math.round(zone.overlap_m2).toLocaleString(locale.lang)} m²
                                                </TableCell>
                                            </TableRow>
                                        ))}
                                    </TableBody>
                                </Table>
                            ))}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader className="flex flex-row items-start justify-between gap-4">
                        <CardTitle>{t('zoning.plans')}</CardTitle>
                        {canPropose && (
                            <Link href="/zoning-plans/new" className={buttonVariants({ size: 'sm' })}>
                                {t('zoning.propose')}
                            </Link>
                        )}
                    </CardHeader>
                    <CardContent>
                        {plans.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('zoning.empty')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('zoning.name')}</TableHead>
                                        <TableHead>{t('zoning.state')}</TableHead>
                                        <TableHead>{t('zoning.effective_from')}</TableHead>
                                        <TableHead>{t('zoning.zones')}</TableHead>
                                        <TableHead>{t('zoning.status')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {plans.map((plan) => (
                                        <TableRow key={plan.id}>
                                            <TableCell>
                                                <Link href={`/zoning-plans/${plan.id}`} className="underline">
                                                    {plan.name}
                                                </Link>
                                            </TableCell>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                {plan.jurisdiction_path}
                                            </TableCell>
                                            <TableCell dir="ltr" className="text-start tabular-nums">
                                                {plan.effective_from}
                                            </TableCell>
                                            <TableCell className="tabular-nums">{plan.zone_count}</TableCell>
                                            <TableCell>
                                                <StatusBadge plan={plan} />
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
