import { Link, router } from '@inertiajs/react';

import AppLayout from '@/components/AppLayout';
import { formatDate } from '@/components/cases/types';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

type Alert = {
    id: number;
    kind: 'reminder' | 'closed' | 'breach' | 'escalation';
    subject: string;
    on_step: boolean;
    number: string;
    due_at: string;
    created_at: string;
    read_at: string | null;
};

const urgent = new Set(['breach', 'escalation']);

export default function Alerts({ alerts }: { alerts: Alert[] }) {
    const { t, locale } = useI18n();
    const date = (value: string) => formatDate(value, locale.lang);
    const subject = (alert: Alert) =>
        alert.on_step
            ? `${t('deadlines.alerts.step')}: ${t(`cases.step_names.${alert.subject}`)}`
            : t(`deadlines.periods.${alert.subject}`);

    function markRead(id: number) {
        router.patch(`/deadline-alerts/${id}`, {}, { preserveScroll: true });
    }

    return (
        <AppLayout title={t('deadlines.alerts.title')}>
            <div className="space-y-6">
                <p className="text-sm text-muted-foreground">{t('deadlines.alerts.hint')}</p>
                <Card>
                    <CardContent>
                        {alerts.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('deadlines.alerts.empty')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('deadlines.state')}</TableHead>
                                        <TableHead>{t('deadlines.alerts.case')}</TableHead>
                                        <TableHead>{t('deadlines.alerts.about')}</TableHead>
                                        <TableHead>{t('deadlines.due')}</TableHead>
                                        <TableHead>{t('deadlines.alerts.raised')}</TableHead>
                                        <TableHead />
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {alerts.map((alert) => (
                                        <TableRow key={alert.id} className={alert.read_at ? 'opacity-60' : undefined}>
                                            <TableCell>
                                                <Badge variant={urgent.has(alert.kind) ? 'destructive' : 'secondary'}>
                                                    {t(`deadlines.alerts.kinds.${alert.kind}`)}
                                                </Badge>
                                            </TableCell>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                <Link href={`/cases/${alert.number}`} className="underline">
                                                    {alert.number}
                                                </Link>
                                            </TableCell>
                                            <TableCell className="whitespace-normal">{subject(alert)}</TableCell>
                                            <TableCell className="tabular-nums">{date(alert.due_at)}</TableCell>
                                            <TableCell className="tabular-nums">{date(alert.created_at)}</TableCell>
                                            <TableCell className="text-end">
                                                {alert.read_at ? (
                                                    <span className="text-xs text-muted-foreground">
                                                        {t('deadlines.alerts.read')}
                                                    </span>
                                                ) : (
                                                    <Button
                                                        size="sm"
                                                        variant="outline"
                                                        onClick={() => markRead(alert.id)}
                                                    >
                                                        {t('deadlines.alerts.mark_read')}
                                                    </Button>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
