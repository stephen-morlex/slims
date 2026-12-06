import { IconAlertTriangle, IconCircleCheck, IconTrendingUp } from '@tabler/icons-react';

import { Badge } from '@/components/ui/badge';
import { Card, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { useI18n } from '@/lib/i18n';

export type Totals = {
    parcels: number;
    parcels_last_30_days: number;
    live_rights: number;
    rights_last_30_days: number;
    open_conflicts: number;
    conflicts_last_30_days: number;
    devices: number;
    quiet_devices: number;
};

function StatCard({
    label,
    value,
    footer,
    badge,
    warn = false,
}: {
    label: string;
    value: number;
    footer: string;
    badge?: string;
    warn?: boolean;
}) {
    const { locale } = useI18n();

    return (
        <Card className="@container/card">
            <CardHeader className="flex-row items-start justify-between gap-2">
                <div className="flex flex-col gap-1.5">
                    <CardDescription>{label}</CardDescription>
                    <CardTitle className="text-2xl font-semibold tabular-nums @[250px]/card:text-3xl">
                        {value.toLocaleString(locale.lang)}
                    </CardTitle>
                </div>
                {badge && (
                    <Badge variant={warn ? 'destructive' : 'outline'}>
                        {warn ? <IconAlertTriangle /> : <IconTrendingUp />}
                        {badge}
                    </Badge>
                )}
            </CardHeader>
            <CardFooter className="flex-col items-start gap-1.5 text-sm">
                <div className="line-clamp-1 flex gap-2 text-muted-foreground">
                    {!warn && !badge && <IconCircleCheck className="size-4" />}
                    {footer}
                </div>
            </CardFooter>
        </Card>
    );
}

export function SectionCards({ totals }: { totals: Totals }) {
    const { t } = useI18n();
    const count = (key: string, value: number) => t(key).replace('{count}', String(value));
    const plus = (value: number) => (value > 0 ? `+${value}` : undefined);

    return (
        <div className="grid grid-cols-1 gap-4 px-4 *:data-[slot=card]:bg-gradient-to-t *:data-[slot=card]:from-primary/5 *:data-[slot=card]:to-card *:data-[slot=card]:shadow-xs lg:px-6 @xl/main:grid-cols-2 @5xl/main:grid-cols-4 dark:*:data-[slot=card]:bg-card">
            <StatCard
                label={t('dashboard.parcels')}
                value={totals.parcels}
                badge={plus(totals.parcels_last_30_days)}
                footer={count('dashboard.parcels_footer', totals.parcels_last_30_days)}
            />
            <StatCard
                label={t('dashboard.rights')}
                value={totals.live_rights}
                badge={plus(totals.rights_last_30_days)}
                footer={count('dashboard.rights_footer', totals.rights_last_30_days)}
            />
            <StatCard
                label={t('dashboard.conflicts')}
                value={totals.open_conflicts}
                badge={totals.open_conflicts > 0 ? String(totals.open_conflicts) : undefined}
                warn={totals.open_conflicts > 0}
                footer={
                    totals.open_conflicts > 0
                        ? count('dashboard.conflicts_footer', totals.conflicts_last_30_days)
                        : t('dashboard.conflicts_ok')
                }
            />
            <StatCard
                label={t('dashboard.devices')}
                value={totals.devices}
                badge={totals.quiet_devices > 0 ? String(totals.quiet_devices) : undefined}
                warn={totals.quiet_devices > 0}
                footer={
                    totals.quiet_devices > 0
                        ? count('dashboard.devices_footer', totals.quiet_devices)
                        : t('dashboard.devices_ok')
                }
            />
        </div>
    );
}
