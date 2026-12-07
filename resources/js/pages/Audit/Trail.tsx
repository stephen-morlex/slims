import AppLayout from '@/components/AppLayout';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

interface Entry {
    sequence: number;
    action: string;
    user_name: string | null;
    device_id: string | null;
    office_id: string;
    ip_address: string | null;
    reason: string | null;
    occurred_at: string;
    after: unknown;
}

export default function Trail({
    entityType,
    entityId,
    entries,
}: {
    entityType: string;
    entityId: string;
    entries: Entry[];
}) {
    const { t } = useI18n();
    const time = (value: string) => new Date(value).toLocaleString(document.documentElement.lang, { timeZone: 'UTC' });
    const entityKey = `audit.entities.${entityType}`;
    const entity = t(entityKey) === entityKey ? entityType : t(entityKey);

    return (
        <AppLayout title={t('audit.title')}>
            <Card>
                <CardHeader>
                    <CardTitle>
                        {t('audit.heading').replace('{type}', entity)}{' '}
                        <span dir="ltr" className="font-mono">
                            {entityId}
                        </span>
                    </CardTitle>
                    <CardDescription>{t('audit.hint')}</CardDescription>
                </CardHeader>
                <CardContent>
                    {entries.length === 0 ? (
                        <p className="text-sm text-muted-foreground">{t('audit.empty')}</p>
                    ) : (
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t('audit.when')}</TableHead>
                                    <TableHead>{t('audit.what')}</TableHead>
                                    <TableHead>{t('audit.who')}</TableHead>
                                    <TableHead>{t('audit.where')}</TableHead>
                                    <TableHead>{t('audit.why')}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {entries.map((entry) => (
                                    <TableRow key={entry.sequence} className="align-top">
                                        <TableCell className="tabular-nums">{time(entry.occurred_at)}</TableCell>
                                        <TableCell dir="ltr" className="rtl:text-right font-mono text-xs">
                                            {entry.action}
                                        </TableCell>
                                        <TableCell>{entry.user_name ?? t('audit.system')}</TableCell>
                                        <TableCell>
                                            <div dir="ltr" className="rtl:text-right">
                                                {entry.device_id ?? t('audit.server')}, {entry.office_id}
                                            </div>
                                            {entry.ip_address && (
                                                <div dir="ltr" className="rtl:text-right text-muted-foreground">
                                                    {entry.ip_address}
                                                </div>
                                            )}
                                        </TableCell>
                                        <TableCell className="max-w-xs whitespace-normal">{entry.reason}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    )}
                </CardContent>
            </Card>
        </AppLayout>
    );
}
