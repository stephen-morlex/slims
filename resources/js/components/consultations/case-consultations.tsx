import { Link } from '@inertiajs/react';

import { ScheduleForm } from '@/components/consultations/consultation-forms';
import { formatDay, type Consultation } from '@/components/consultations/types';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

interface Props {
    number: string;
    consultations: Consultation[];
    canWork: boolean;
}

/** The consultations called on a case, with the form to call one for officers who work it (B5.3). */
export default function CaseConsultations({ number, consultations, canWork }: Props) {
    const { t, locale } = useI18n();
    const day = (value: string) => formatDay(value, locale.lang);
    const anyOpen = consultations.some((consultation) => consultation.status !== 'closed');

    return (
        <Card>
            <CardHeader>
                <CardTitle>{t('consultations.title')}</CardTitle>
                <CardDescription>{t('consultations.hint')}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
                {consultations.length === 0 ? (
                    <p className="text-sm text-muted-foreground">{t('consultations.empty')}</p>
                ) : (
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t('consultations.planned_on')}</TableHead>
                                <TableHead>{t('consultations.place')}</TableHead>
                                <TableHead>{t('consultations.women')}</TableHead>
                                <TableHead>{t('consultations.men')}</TableHead>
                                <TableHead>{t('consultations.objections')}</TableHead>
                                <TableHead>{t('consultations.status')}</TableHead>
                                <TableHead />
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {consultations.map((consultation) => (
                                <TableRow key={consultation.id}>
                                    <TableCell className="tabular-nums">
                                        {day(consultation.held_on ?? consultation.planned_on)}
                                    </TableCell>
                                    <TableCell className="whitespace-normal">{consultation.place}</TableCell>
                                    <TableCell className="tabular-nums">{consultation.women}</TableCell>
                                    <TableCell className="tabular-nums">{consultation.men}</TableCell>
                                    <TableCell className="tabular-nums">{consultation.objections}</TableCell>
                                    <TableCell>
                                        <Badge variant={consultation.status === 'closed' ? 'outline' : 'secondary'}>
                                            {t(`consultations.statuses.${consultation.status}`)}
                                        </Badge>
                                    </TableCell>
                                    <TableCell>
                                        <Link
                                            href={`/cases/${number}/consultations/${consultation.id}`}
                                            className="underline"
                                        >
                                            {t('consultations.open')}
                                        </Link>
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                )}
                {canWork && !anyOpen && <ScheduleForm number={number} />}
            </CardContent>
        </Card>
    );
}
