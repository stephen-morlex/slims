import { Link } from '@inertiajs/react';
import { lazy, Suspense, type ReactNode } from 'react';

import AppLayout from '@/components/AppLayout';
import {
    formatDay,
    type Attendance,
    type Consultation,
    type Objection,
    type Signatory,
} from '@/components/consultations/types';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

const forms = () => import('@/components/cases/case-forms');
const MeetingForm = lazy(() => forms().then((module) => ({ default: module.MeetingForm })));
const SignatoryForm = lazy(() => forms().then((module) => ({ default: module.SignatoryForm })));
const ObjectionForm = lazy(() => forms().then((module) => ({ default: module.ObjectionForm })));
const ResponseForm = lazy(() => forms().then((module) => ({ default: module.ResponseForm })));
const CloseForm = lazy(() => forms().then((module) => ({ default: module.CloseForm })));

interface Props {
    case: { number: string; case_type: string; summary: string; status: string; current_step: string };
    consultation: Consultation;
    attendance: Attendance[];
    signatories: Signatory[];
    objections: Objection[];
    roles: string[];
    canWork: boolean;
}

/** One community consultation on a case: notice, meeting and attendance, marks and objections (B5.3). */
export default function Show({ case: item, consultation, attendance, signatories, objections, roles, canWork }: Props) {
    const { t, locale } = useI18n();
    const day = (value: string) => formatDay(value, locale.lang);
    const fallback = <Skeleton className="h-24 w-full" />;
    const held = consultation.held_on !== null;
    const base = { number: item.number, consultationId: consultation.id };

    return (
        <AppLayout title={`${t('consultations.consultation')} · ${item.number}`}>
            <div className="space-y-6">
                <Link href={`/cases/${item.number}`} className="text-sm underline">
                    {t('consultations.back')} {item.number}
                </Link>

                <Card>
                    <CardHeader>
                        <CardTitle className="flex flex-wrap items-center gap-2">
                            {t('consultations.notice')}
                            <Badge variant={consultation.status === 'closed' ? 'outline' : 'secondary'}>
                                {t(`consultations.statuses.${consultation.status}`)}
                            </Badge>
                        </CardTitle>
                        <CardDescription>{consultation.agenda}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <dl className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
                            <Term label={t('consultations.place')}>{consultation.place}</Term>
                            <Term label={t('consultations.planned_on')}>{day(consultation.planned_on)}</Term>
                            <Term label={t('consultations.notice_given_on')}>{day(consultation.notice_given_on)}</Term>
                            <Term label={t('consultations.notice_due_on')}>{day(consultation.notice_due_on)}</Term>
                            <Term label={t('consultations.notice_methods')}>
                                {consultation.notice_methods
                                    .split(',')
                                    .map((method) => t(`consultations.methods.${method}`))
                                    .join(locale.dir === 'rtl' ? '، ' : ', ')}
                            </Term>
                            <Term label={t('consultations.step')}>{t(`cases.step_names.${consultation.step}`)}</Term>
                            <Term label={t('consultations.scheduled_by')}>{consultation.scheduled_by_name}</Term>
                            {consultation.closed_by_name && consultation.closed_at && (
                                <Term label={t('consultations.closed_by')}>
                                    {consultation.closed_by_name}, {day(consultation.closed_at.slice(0, 10))}
                                </Term>
                            )}
                        </dl>
                        <p className="mt-4 text-sm whitespace-pre-line">{consultation.notice_text}</p>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('consultations.meeting')}</CardTitle>
                    </CardHeader>
                    <CardContent className="space-y-4">
                        {held && (
                            <>
                                <dl className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
                                    <Term label={t('consultations.held_on')}>
                                        {day(consultation.held_on as string)}
                                    </Term>
                                    <Term label={t('consultations.chaired_by')}>{consultation.chaired_by}</Term>
                                    <Term label={t('consultations.recorded_by')}>{consultation.recorded_by_name}</Term>
                                </dl>
                                {consultation.women === 0 && (
                                    <Alert>
                                        <AlertDescription>{t('consultations.no_women')}</AlertDescription>
                                    </Alert>
                                )}
                                <Table>
                                    <TableHeader>
                                        <TableRow>
                                            <TableHead>{t('consultations.role')}</TableHead>
                                            <TableHead>{t('consultations.women')}</TableHead>
                                            <TableHead>{t('consultations.men')}</TableHead>
                                            <TableHead>{t('consultations.total')}</TableHead>
                                        </TableRow>
                                    </TableHeader>
                                    <TableBody>
                                        {attendance.map((row) => (
                                            <TableRow key={row.role}>
                                                <TableCell>{t(`consultations.roles.${row.role}`)}</TableCell>
                                                <TableCell className="tabular-nums">{row.women}</TableCell>
                                                <TableCell className="tabular-nums">{row.men}</TableCell>
                                                <TableCell className="tabular-nums">{row.women + row.men}</TableCell>
                                            </TableRow>
                                        ))}
                                        <TableRow className="font-medium">
                                            <TableCell>{t('consultations.total')}</TableCell>
                                            <TableCell className="tabular-nums">{consultation.women}</TableCell>
                                            <TableCell className="tabular-nums">{consultation.men}</TableCell>
                                            <TableCell className="tabular-nums">
                                                {consultation.women + consultation.men}
                                            </TableCell>
                                        </TableRow>
                                    </TableBody>
                                </Table>
                                <div>
                                    <h3 className="text-sm font-medium">{t('consultations.minutes')}</h3>
                                    <p className="text-sm whitespace-pre-line">{consultation.minutes}</p>
                                </div>
                            </>
                        )}
                        {canWork && (
                            <Suspense fallback={fallback}>
                                <MeetingForm
                                    number={item.number}
                                    consultation={consultation}
                                    attendance={attendance}
                                    roles={roles}
                                />
                            </Suspense>
                        )}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('consultations.signatories')}</CardTitle>
                    </CardHeader>
                    <CardContent className="space-y-4">
                        {signatories.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('consultations.signatories_empty')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('consultations.name')}</TableHead>
                                        <TableHead>{t('consultations.role')}</TableHead>
                                        <TableHead>{t('consultations.gender')}</TableHead>
                                        <TableHead>{t('consultations.mark')}</TableHead>
                                        <TableHead>{t('consultations.witnessed_by')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {signatories.map((signatory) => (
                                        <TableRow key={signatory.id}>
                                            <TableCell>{signatory.name}</TableCell>
                                            <TableCell>{t(`consultations.roles.${signatory.role}`)}</TableCell>
                                            <TableCell>{t(`consultations.genders.${signatory.gender}`)}</TableCell>
                                            <TableCell>{t(`consultations.marks.${signatory.mark}`)}</TableCell>
                                            <TableCell>{signatory.witnessed_by ?? '—'}</TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                        {canWork && held && (
                            <Suspense fallback={fallback}>
                                <SignatoryForm {...base} roles={roles} />
                            </Suspense>
                        )}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('consultations.objections')}</CardTitle>
                    </CardHeader>
                    <CardContent className="space-y-4">
                        {objections.length === 0 && (
                            <p className="text-sm text-muted-foreground">{t('consultations.objections_empty')}</p>
                        )}
                        <ul className="space-y-4">
                            {objections.map((objection) => (
                                <li key={objection.id} className="rounded-md border p-3 text-sm">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="font-medium">{objection.objector_name}</span>
                                        <span className="text-muted-foreground">
                                            {t(`consultations.genders.${objection.objector_gender}`)},{' '}
                                            {day(objection.raised_on)}
                                        </span>
                                        <Badge variant={objection.outcome ? 'outline' : 'destructive'}>
                                            {objection.outcome
                                                ? t(`consultations.outcomes.${objection.outcome}`)
                                                : t('consultations.unanswered')}
                                        </Badge>
                                    </div>
                                    <p className="mt-1 whitespace-pre-line">{objection.grounds}</p>
                                    {objection.response && (
                                        <p className="mt-1 text-muted-foreground">
                                            {objection.responded_by_name}: {objection.response}
                                        </p>
                                    )}
                                    {canWork && !objection.outcome && (
                                        <Suspense fallback={fallback}>
                                            <ResponseForm {...base} objection={objection} />
                                        </Suspense>
                                    )}
                                </li>
                            ))}
                        </ul>
                        {canWork && (
                            <Suspense fallback={fallback}>
                                <ObjectionForm {...base} />
                            </Suspense>
                        )}
                    </CardContent>
                </Card>

                {canWork && held && (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('consultations.close')}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Suspense fallback={fallback}>
                                <CloseForm {...base} />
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
