import { lazy, Suspense } from 'react';

import { formatDate } from '@/components/cases/types';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const StartDeadlineForm = lazy(() =>
    import('@/components/cases/deadline-forms').then((forms) => ({
        default: forms.StartDeadlineForm,
    })),
);
const MeetDutyForm = lazy(() =>
    import('@/components/cases/deadline-forms').then((forms) => ({
        default: forms.MeetDutyForm,
    })),
);

export type Period = {
    code: string;
    kind: 'window' | 'duty';
    unit: 'days' | 'months';
    parameter: string;
    default: number;
    section: string;
};

export type Deadline = {
    id: number;
    period: string;
    kind: 'window' | 'duty';
    starts_at: string;
    due_at: string;
    rule_set_version: number;
    started_by_name: string | null;
    met_by_name: string | null;
    met_at: string | null;
    met_note: string | null;
    state: 'running' | 'due_soon' | 'closed' | 'breached' | 'escalated' | 'met';
};

const urgent = new Set(['breached', 'escalated', 'overdue']);

export function StateBadge({ state }: { state: string }) {
    const { t } = useI18n();
    const variant = urgent.has(state) ? 'destructive' : state === 'due_soon' ? 'secondary' : 'outline';

    return <Badge variant={variant}>{t(`deadlines.states.${state}`)}</Badge>;
}

interface Props {
    number: string;
    currentStep: string | null;
    stepDueAt: string;
    stepOverdue: boolean;
    deadlines: Deadline[];
    periods: Period[];
    canWork: boolean;
}

/** The current step deadline and the statutory periods on a case, with forms for officers who work it (B5.6). */
export default function CaseDeadlines({
    number,
    currentStep,
    stepDueAt,
    stepOverdue,
    deadlines,
    periods,
    canWork,
}: Props) {
    const { t, locale } = useI18n();
    const date = (value: string) => formatDate(value, locale.lang);
    const sections = Object.fromEntries(periods.map((period) => [period.code, period.section]));
    const unmetDuties = deadlines.filter((deadline) => deadline.kind === 'duty' && deadline.state !== 'met');

    return (
        <Card>
            <CardHeader>
                <CardTitle>{t('deadlines.title')}</CardTitle>
                <CardDescription>{t('deadlines.hint')}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead>{t('deadlines.period')}</TableHead>
                            <TableHead>{t('deadlines.kind')}</TableHead>
                            <TableHead>{t('deadlines.law')}</TableHead>
                            <TableHead>{t('deadlines.began')}</TableHead>
                            <TableHead>{t('deadlines.due')}</TableHead>
                            <TableHead>{t('deadlines.state')}</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {currentStep && (
                            <TableRow>
                                <TableCell>
                                    {t('deadlines.current_step')}: {t(`cases.step_names.${currentStep}`)}
                                </TableCell>
                                <TableCell>{t('deadlines.kinds.duty')}</TableCell>
                                <TableCell>—</TableCell>
                                <TableCell>—</TableCell>
                                <TableCell className="tabular-nums">{date(stepDueAt)}</TableCell>
                                <TableCell>
                                    <StateBadge state={stepOverdue ? 'overdue' : 'running'} />
                                </TableCell>
                            </TableRow>
                        )}
                        {deadlines.map((deadline) => (
                            <TableRow key={deadline.id}>
                                <TableCell className="whitespace-normal">
                                    {t(`deadlines.periods.${deadline.period}`)}
                                    {deadline.met_note && (
                                        <p className="text-xs text-muted-foreground">
                                            {t('deadlines.met_by')} {deadline.met_by_name}: {deadline.met_note}
                                        </p>
                                    )}
                                </TableCell>
                                <TableCell>{t(`deadlines.kinds.${deadline.kind}`)}</TableCell>
                                <TableCell dir="ltr" className="text-start text-xs">
                                    {sections[deadline.period]}
                                </TableCell>
                                <TableCell className="tabular-nums">{date(deadline.starts_at)}</TableCell>
                                <TableCell className="tabular-nums">{date(deadline.due_at)}</TableCell>
                                <TableCell>
                                    <StateBadge state={deadline.state} />
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
                {deadlines.length === 0 && <p className="text-sm text-muted-foreground">{t('deadlines.empty')}</p>}
                {canWork && (
                    <Suspense fallback={<Skeleton className="h-24 w-full" />}>
                        <div className="grid gap-6 md:grid-cols-2">
                            <StartDeadlineForm number={number} periods={periods} />
                            {unmetDuties.length > 0 && <MeetDutyForm number={number} duties={unmetDuties} />}
                        </div>
                    </Suspense>
                )}
            </CardContent>
        </Card>
    );
}
