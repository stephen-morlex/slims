import { lazy, Suspense, type ReactNode } from 'react';

import AppLayout from '@/components/AppLayout';
import CaseDeadlines, { type Deadline, type Period } from '@/components/cases/case-deadlines';
import type { Case, CaseType } from '@/components/cases/types';
import type { Consultation } from '@/components/consultations/types';
import { formatDate } from '@/components/cases/types';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const AssignForm = lazy(() =>
    import('@/components/cases/case-forms').then((forms) => ({
        default: forms.AssignForm,
    })),
);
const CompleteStepForm = lazy(() =>
    import('@/components/cases/case-forms').then((forms) => ({
        default: forms.CompleteStepForm,
    })),
);
const ProposeForm = lazy(() =>
    import('@/components/cases/case-forms').then((forms) => ({
        default: forms.ProposeForm,
    })),
);
const DecideForm = lazy(() =>
    import('@/components/cases/case-forms').then((forms) => ({
        default: forms.DecideForm,
    })),
);
const CaseConsultations = lazy(() =>
    import('@/components/cases/case-forms').then((forms) => ({
        default: forms.CaseConsultations,
    })),
);
const DeclareForm = lazy(() =>
    import('@/components/cases/case-forms').then((forms) => ({
        default: forms.DeclareForm,
    })),
);

type Step = {
    step: string;
    assignee_name: string | null;
    entered_at: string;
    due_at: string;
    completed_by_name: string | null;
    completed_at: string | null;
    note: string | null;
};

interface Props {
    case: Case;
    caseType: CaseType;
    steps: Step[];
    candidates: { id: number; name: string }[];
    can: { work: boolean; decide: boolean; declare: boolean };
    conflicted: boolean;
    deadlines: Deadline[];
    periods: Period[];
    consultations: Consultation[];
}

export default function Show({
    case: item,
    caseType,
    steps,
    candidates,
    can,
    conflicted,
    deadlines,
    periods,
    consultations,
}: Props) {
    const { t, locale } = useI18n();
    const date = (value: string) => formatDate(value, locale.lang);
    const atDecisionStep = caseType.steps[caseType.steps.length - 1]?.step === item.current_step;
    const fallback = <Skeleton className="h-24 w-full" />;

    return (
        <AppLayout title={`${t('cases.number')} ${item.number}`}>
            <div className="space-y-6">
                {conflicted && (
                    <Alert>
                        <AlertDescription>{t('cases.conflicted')}</AlertDescription>
                    </Alert>
                )}

                <Card>
                    <CardHeader>
                        <CardTitle>{t(`cases.types.${item.case_type}`)}</CardTitle>
                        <CardDescription>{item.summary}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <dl className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
                            <Term label={t('cases.status')}>
                                <Badge variant={item.overdue ? 'destructive' : 'outline'}>
                                    {item.decision
                                        ? t(`cases.outcomes.${item.decision}`)
                                        : item.overdue
                                          ? t('cases.overdue')
                                          : t(`cases.statuses.${item.status}`)}
                                </Badge>
                            </Term>
                            <Term label={t('cases.step')}>{t(`cases.step_names.${item.current_step}`)}</Term>
                            <Term label={t('cases.assignee')}>{item.assignee_name ?? t('cases.unassigned')}</Term>
                            {item.status === 'open' && <Term label={t('cases.due')}>{date(item.due_at)}</Term>}
                            <Term label={t('cases.jurisdiction')}>
                                <span dir="ltr" className="font-mono text-xs">
                                    {item.jurisdiction_path}
                                </span>
                            </Term>
                            <Term label={t('cases.rule_set')}>{item.rule_set_version}</Term>
                            <Term label={t('cases.opened')}>
                                {item.opened_by_name}, {date(item.opened_at)}
                            </Term>
                            {item.parcel_id && (
                                <Term label={t('cases.parcel')}>
                                    <span dir="ltr" className="font-mono text-xs">
                                        {item.parcel_id}
                                    </span>
                                </Term>
                            )}
                            {item.applicant_ref && <Term label={t('cases.applicant')}>{item.applicant_ref}</Term>}
                        </dl>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('cases.steps')}</CardTitle>
                    </CardHeader>
                    <CardContent className="space-y-4">
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t('cases.step')}</TableHead>
                                    <TableHead>{t('cases.assignee')}</TableHead>
                                    <TableHead>{t('cases.entered')}</TableHead>
                                    <TableHead>{t('cases.due')}</TableHead>
                                    <TableHead>{t('cases.completed')}</TableHead>
                                    <TableHead>{t('cases.note')}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {steps.map((step, index) => (
                                    <TableRow key={index}>
                                        <TableCell>{t(`cases.step_names.${step.step}`)}</TableCell>
                                        <TableCell>{step.assignee_name ?? '—'}</TableCell>
                                        <TableCell className="tabular-nums">{date(step.entered_at)}</TableCell>
                                        <TableCell className="tabular-nums">{date(step.due_at)}</TableCell>
                                        <TableCell>
                                            {step.completed_at
                                                ? `${step.completed_by_name}, ${date(step.completed_at)}`
                                                : t('cases.in_progress')}
                                        </TableCell>
                                        <TableCell className="whitespace-normal">{step.note ?? ''}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                        {can.work && (
                            <Suspense fallback={fallback}>
                                <AssignForm number={item.number} candidates={candidates} current={item.assignee_id} />
                                {!atDecisionStep && (
                                    <div className="mt-4">
                                        <CompleteStepForm number={item.number} />
                                    </div>
                                )}
                            </Suspense>
                        )}
                    </CardContent>
                </Card>

                <CaseDeadlines
                    number={item.number}
                    currentStep={item.status === 'open' ? item.current_step : null}
                    stepDueAt={item.due_at}
                    stepOverdue={item.overdue}
                    deadlines={deadlines}
                    periods={periods}
                    canWork={can.work}
                />

                <Suspense fallback={fallback}>
                    <CaseConsultations number={item.number} consultations={consultations} canWork={can.work} />
                </Suspense>

                {(atDecisionStep || item.decision) && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('cases.decision')}</CardTitle>
                        </CardHeader>
                        <CardContent className="space-y-4 text-sm">
                            {item.decision && (
                                <dl className="grid gap-x-6 gap-y-2 sm:grid-cols-2">
                                    <Term label={t('cases.decision')}>{t(`cases.outcomes.${item.decision}`)}</Term>
                                    <Term label={t('cases.proposed_by')}>{item.proposed_by_name}</Term>
                                    <Term label={t('cases.decided_by')}>
                                        {item.decided_by_name}, {item.decided_at && date(item.decided_at)}
                                    </Term>
                                    <Term label={t('cases.rule_set')}>{item.decision_rule_set_version}</Term>
                                    <Term label={t('cases.reasons')}>{item.reasons}</Term>
                                </dl>
                            )}
                            {!item.decision && item.proposed_outcome && (
                                <div className="space-y-1">
                                    <Badge variant="secondary">{t('cases.pending')}</Badge>
                                    <p>
                                        {t(`cases.outcomes.${item.proposed_outcome}`)}: {item.proposal_reasons}
                                    </p>
                                    <p className="text-muted-foreground">
                                        {t('cases.proposed_by')} {item.proposed_by_name}
                                    </p>
                                </div>
                            )}
                            <Suspense fallback={fallback}>
                                {can.decide && item.decision_id && <DecideForm decisionId={item.decision_id} />}
                                {can.work && !item.decision_id && <ProposeForm number={item.number} />}
                            </Suspense>
                        </CardContent>
                    </Card>
                )}

                {can.declare && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('cases.declare')}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Suspense fallback={fallback}>
                                <DeclareForm number={item.number} />
                            </Suspense>
                        </CardContent>
                    </Card>
                )}
            </div>
        </AppLayout>
    );
}

function Term({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div>
            <dt className="text-muted-foreground">{label}</dt>
            <dd>{children}</dd>
        </div>
    );
}
