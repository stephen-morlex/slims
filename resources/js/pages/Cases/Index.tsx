import { Link } from '@inertiajs/react';
import { lazy, Suspense } from 'react';

import AppLayout from '@/components/AppLayout';
import type { Case, CaseType } from '@/components/cases/types';
import { formatDate } from '@/components/cases/types';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const OpenCase = lazy(() => import('@/components/cases/open-case-form'));

type Unit = { path: string; name: string };

interface Props {
    cases: Case[];
    caseTypes: CaseType[];
    units: Unit[];
    canOpen: boolean;
}

export default function Index({ cases, caseTypes, units, canOpen }: Props) {
    const { t, locale } = useI18n();

    return (
        <AppLayout title={t('cases.title')}>
            <div className="space-y-6">
                <p className="text-sm text-muted-foreground">{t('cases.hint')}</p>

                <Card>
                    <CardContent>
                        {cases.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('cases.empty')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('cases.number')}</TableHead>
                                        <TableHead>{t('cases.type')}</TableHead>
                                        <TableHead>{t('cases.jurisdiction')}</TableHead>
                                        <TableHead>{t('cases.step')}</TableHead>
                                        <TableHead>{t('cases.assignee')}</TableHead>
                                        <TableHead>{t('cases.due')}</TableHead>
                                        <TableHead>{t('cases.status')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {cases.map((item) => (
                                        <TableRow key={item.id}>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                <Link href={`/cases/${item.number}`} className="underline">
                                                    {item.number}
                                                </Link>
                                            </TableCell>
                                            <TableCell>{t(`cases.types.${item.case_type}`)}</TableCell>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                {item.jurisdiction_path}
                                            </TableCell>
                                            <TableCell>{t(`cases.step_names.${item.current_step}`)}</TableCell>
                                            <TableCell>{item.assignee_name ?? t('cases.unassigned')}</TableCell>
                                            <TableCell className="tabular-nums">
                                                {item.status === 'open' ? formatDate(item.due_at, locale.lang) : '—'}
                                            </TableCell>
                                            <TableCell>
                                                {item.overdue ? (
                                                    <Badge variant="destructive">{t('cases.overdue')}</Badge>
                                                ) : (
                                                    <Badge variant={item.status === 'open' ? 'outline' : 'secondary'}>
                                                        {item.decision
                                                            ? t(`cases.outcomes.${item.decision}`)
                                                            : t(`cases.statuses.${item.status}`)}
                                                    </Badge>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>

                {canOpen && (
                    <Suspense fallback={<Skeleton className="h-64 w-full" />}>
                        <OpenCase caseTypes={caseTypes} units={units} />
                    </Suspense>
                )}
            </div>
        </AppLayout>
    );
}
