import { Link } from '@inertiajs/react';
import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import { StandingBadges, type ListedParty } from '@/components/parties/standing';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const PartyFilters = lazy(() => import('@/components/parties/party-filters'));

const PAGE_SIZE = 50;

export default function Index({
    parties,
    filters,
    canRecord,
}: {
    parties: ListedParty[];
    filters: { q: string; party_type: string | null };
    canRecord: boolean;
}) {
    const { t, locale } = useI18n();

    return (
        <AppLayout title={t('party.title')}>
            <Card>
                <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-4">
                    <div className="space-y-1.5">
                        <CardTitle>{t('party.title')}</CardTitle>
                        <CardDescription>{t('party.create_hint')}</CardDescription>
                    </div>
                    {canRecord && <Button render={<Link href="/parties/new" />}>{t('party.new')}</Button>}
                </CardHeader>
                <CardContent className="space-y-4">
                    <Suspense fallback={<Skeleton className="h-9 w-full" />}>
                        <PartyFilters filters={filters} />
                    </Suspense>

                    {parties.length === 0 ? (
                        <p className="py-8 text-center text-sm text-muted-foreground">{t('party.none')}</p>
                    ) : (
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t('party.name')}</TableHead>
                                    <TableHead>{t('party.type')}</TableHead>
                                    <TableHead>{t('party.identity')}</TableHead>
                                    <TableHead>{t('party.recorded_at')}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {parties.map((party) => (
                                    <TableRow key={party.id}>
                                        <TableCell className="font-medium">
                                            <Link href={`/parties/${party.id}`} className="hover:underline">
                                                {party.name}
                                            </Link>
                                            {(party.national_id ?? party.registration_number) && (
                                                <span dir="ltr" className="ms-2 text-xs text-muted-foreground">
                                                    {party.national_id ?? party.registration_number}
                                                </span>
                                            )}
                                        </TableCell>
                                        <TableCell>{t(`party.types.${party.party_type}`)}</TableCell>
                                        <TableCell>
                                            <StandingBadges party={party} />
                                        </TableCell>
                                        <TableCell>
                                            {new Date(party.created_at).toLocaleDateString(locale.lang)}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    )}
                    {parties.length === PAGE_SIZE && (
                        <p className="text-sm text-muted-foreground">
                            {t('party.limit_hint').replace('{count}', String(PAGE_SIZE))}
                        </p>
                    )}
                </CardContent>
            </Card>
        </AppLayout>
    );
}
