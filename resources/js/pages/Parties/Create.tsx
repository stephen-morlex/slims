import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { useI18n } from '@/lib/i18n';

const PartyForm = lazy(() => import('@/components/parties/party-form'));

export default function Create() {
    const { t } = useI18n();

    return (
        <AppLayout title={t('party.new')}>
            <Card className="max-w-2xl">
                <CardHeader>
                    <CardTitle>{t('party.new')}</CardTitle>
                    <CardDescription>{t('party.create_hint')}</CardDescription>
                </CardHeader>
                <CardContent>
                    <Suspense fallback={<Skeleton className="h-64 w-full" />}>
                        <PartyForm />
                    </Suspense>
                </CardContent>
            </Card>
        </AppLayout>
    );
}
