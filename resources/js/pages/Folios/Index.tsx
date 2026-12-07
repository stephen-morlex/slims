import { Link } from '@inertiajs/react';
import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const FolioFilters = lazy(() => import('@/components/folios/folio-filters'));

const PAGE_SIZE = 50;

type ListedFolio = {
    id: string;
    number: string;
    parcel_id: string;
    status: 'open' | 'closed';
    county: string;
    payam: string;
    holders: string | null;
    live_encumbrances: number;
    opened_at: string;
};

export default function Index({ folios, filters }: { folios: ListedFolio[]; filters: { q: string } }) {
    const { t, locale } = useI18n();

    return (
        <AppLayout title={t('folio.title')}>
            <Card>
                <CardHeader>
                    <CardTitle>{t('folio.title')}</CardTitle>
                    <CardDescription>{t('folio.hint')}</CardDescription>
                </CardHeader>
                <CardContent className="space-y-4">
                    <Suspense fallback={<Skeleton className="h-9 w-full" />}>
                        <FolioFilters filters={filters} />
                    </Suspense>

                    {folios.length === 0 ? (
                        <p className="py-8 text-center text-sm text-muted-foreground">{t('folio.none')}</p>
                    ) : (
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t('folio.number')}</TableHead>
                                    <TableHead>{t('folio.location')}</TableHead>
                                    <TableHead>{t('folio.holders')}</TableHead>
                                    <TableHead>{t('folio.encumbrances')}</TableHead>
                                    <TableHead>{t('folio.status')}</TableHead>
                                    <TableHead>{t('folio.opened_at')}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {folios.map((folio) => (
                                    <TableRow key={folio.id}>
                                        <TableCell className="font-medium">
                                            <Link
                                                href={`/folios/${folio.id}`}
                                                dir="ltr"
                                                className="font-mono hover:underline"
                                            >
                                                {folio.number}
                                            </Link>
                                        </TableCell>
                                        <TableCell>
                                            {folio.county} / {folio.payam}
                                        </TableCell>
                                        <TableCell className="max-w-xs whitespace-normal">
                                            {folio.holders ?? '—'}
                                        </TableCell>
                                        <TableCell className="tabular-nums">
                                            {folio.live_encumbrances.toLocaleString(locale.lang)}
                                        </TableCell>
                                        <TableCell>
                                            <Badge variant={folio.status === 'open' ? 'outline' : 'secondary'}>
                                                {t(`folio.statuses.${folio.status}`)}
                                            </Badge>
                                        </TableCell>
                                        <TableCell>
                                            {new Date(folio.opened_at).toLocaleDateString(locale.lang)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    )}
                    {folios.length === PAGE_SIZE && (
                        <p className="text-sm text-muted-foreground">
                            {t('folio.limit_hint').replace('{count}', String(PAGE_SIZE))}
                        </p>
                    )}
                </CardContent>
            </Card>
        </AppLayout>
    );
}
