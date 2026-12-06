import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import type { ActivityDay } from '@/components/dashboard/chart-area-interactive';
import { SectionCards, type Totals } from '@/components/dashboard/section-cards';
import { Badge } from '@/components/ui/badge';
import { Skeleton } from '@/components/ui/skeleton';
import { useI18n } from '@/lib/i18n';

// The chart (recharts) and the work table (dnd-kit, TanStack Table) are most of the dashboard's
// weight: they load after the cards, so the page shows on a slow link first (B1.12 budget).
const ChartAreaInteractive = lazy(() =>
    import('@/components/dashboard/chart-area-interactive').then((module) => ({
        default: module.ChartAreaInteractive,
    })),
);
const SampleWorkTable = lazy(() =>
    Promise.all([import('@/components/dashboard/data-table'), import('@/components/dashboard/data.json')]).then(
        ([table, data]) => ({ default: () => <table.DataTable data={data.default} /> }),
    ),
);

interface Role {
    id: number;
    role_code: string;
    role_name: string;
    jurisdiction_path: string | null;
}

export default function Dashboard({
    user,
    roles,
    totals,
    activity,
}: {
    user: { name: string };
    roles: Role[];
    totals: Totals;
    activity: ActivityDay[];
}) {
    const { t } = useI18n();

    return (
        <AppLayout title={t('dashboard.welcome').replace('{name}', user.name)} bare>
            <div className="flex flex-wrap items-center gap-2 px-4 text-sm lg:px-6">
                <span className="text-muted-foreground">{t('dashboard.roles')}:</span>
                {roles.length === 0 ? (
                    <span>{t('dashboard.no_roles')}</span>
                ) : (
                    roles.map((role) => (
                        <Badge key={role.id} variant="outline">
                            {role.role_name} · {role.jurisdiction_path ?? t('dashboard.national')}
                        </Badge>
                    ))
                )}
            </div>
            <SectionCards totals={totals} />
            <div className="px-4 lg:px-6">
                <Suspense fallback={<Skeleton className="h-[370px] w-full rounded-xl" />}>
                    <ChartAreaInteractive activity={activity} />
                </Suspense>
            </div>
            <p className="px-4 text-xs text-muted-foreground lg:px-6">{t('dashboard.sample')}</p>
            <Suspense fallback={<Skeleton className="mx-4 h-96 rounded-xl lg:mx-6" />}>
                <SampleWorkTable />
            </Suspense>
        </AppLayout>
    );
}
