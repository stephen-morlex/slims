import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import { Skeleton } from '@/components/ui/skeleton';
import { useI18n } from '@/lib/i18n';

const PlanForm = lazy(() => import('@/components/zoning/plan-form'));

export default function Create({ states, landUses }: { states: { path: string; name: string }[]; landUses: string[] }) {
    const { t } = useI18n();

    return (
        <AppLayout title={t('zoning.propose')}>
            <Suspense fallback={<Skeleton className="h-96 w-full" />}>
                <PlanForm states={states} landUses={landUses} />
            </Suspense>
        </AppLayout>
    );
}
