import AppLayout from '@/components/AppLayout';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

type OwnChain = {
    device_id: string;
    head_sequence: number | null;
    unforwarded: number;
    oldest_unforwarded_minutes: number | null;
    refused_upstream: number;
    downstream_head: number | null;
    upstream_feed_head: number | null;
};

type DeviceLag = {
    id: string;
    office_id: string;
    kind: 'tablet' | 'relay';
    revoked: boolean;
    head_sequence: number | null;
    last_contact_at: string | null;
    minutes_since_contact: number | null;
    unforwarded: number;
    conflicts: number;
    rejected: number;
    refused_upstream: number;
    quiet: boolean;
};

type Problem = {
    device_id: string;
    sequence: number;
    event_type: string | null;
    outcome: 'conflict' | 'rejected' | 'refused_upstream';
    reason: string | null;
    received_at: string;
};

type Overview = { own: OwnChain; devices: DeviceLag[]; problems: Problem[]; quiet_after_hours: number };

function Stat({ label, value }: { label: string; value: string | number }) {
    return (
        <div className="space-y-1">
            <p className="text-xs text-muted-foreground">{label}</p>
            <p className="text-lg font-semibold tabular-nums">{value}</p>
        </div>
    );
}

export default function Monitor({ overview }: { overview: Overview }) {
    const { t } = useI18n();
    const { own, devices, problems } = overview;
    const none = t('sync.none');
    const minutes = (value: number | null) => (value === null ? none : `${value} ${t('sync.minutes')}`);
    const time = (value: string | null) =>
        value === null ? t('sync.never') : new Date(value).toLocaleString(document.documentElement.lang);

    return (
        <AppLayout title={t('sync.title')}>
            <div className="space-y-6">
                <Card>
                    <CardHeader>
                        <CardTitle>{t('sync.own_chain')}</CardTitle>
                        <CardDescription dir="ltr" className="text-start">
                            {own.device_id}
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-6">
                        <Stat label={t('sync.head')} value={own.head_sequence ?? none} />
                        <Stat label={t('sync.unforwarded')} value={own.unforwarded} />
                        <Stat label={t('sync.oldest')} value={minutes(own.oldest_unforwarded_minutes)} />
                        <Stat label={t('sync.refused_upstream')} value={own.refused_upstream} />
                        <Stat label={t('sync.downstream_head')} value={own.downstream_head ?? none} />
                        <Stat label={t('sync.upstream_feed')} value={own.upstream_feed_head ?? none} />
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('sync.devices')}</CardTitle>
                        <CardDescription>
                            {t('sync.quiet_hint').replace('{hours}', String(overview.quiet_after_hours))}
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        {devices.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('sync.no_devices')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('sync.device')}</TableHead>
                                        <TableHead>{t('sync.office')}</TableHead>
                                        <TableHead>{t('sync.head')}</TableHead>
                                        <TableHead>{t('sync.last_contact')}</TableHead>
                                        <TableHead>{t('sync.unforwarded')}</TableHead>
                                        <TableHead>{t('sync.conflicts')}</TableHead>
                                        <TableHead>{t('sync.rejected')}</TableHead>
                                        <TableHead>{t('sync.status')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {devices.map((device) => (
                                        <TableRow key={device.id}>
                                            <TableCell dir="ltr" className="text-start font-medium">
                                                {device.id}
                                                {device.kind === 'relay' && (
                                                    <Badge variant="outline" className="ms-2">
                                                        relay
                                                    </Badge>
                                                )}
                                            </TableCell>
                                            <TableCell>{device.office_id}</TableCell>
                                            <TableCell className="tabular-nums">
                                                {device.head_sequence ?? none}
                                            </TableCell>
                                            <TableCell>{time(device.last_contact_at)}</TableCell>
                                            <TableCell className="tabular-nums">{device.unforwarded}</TableCell>
                                            <TableCell className="tabular-nums">{device.conflicts}</TableCell>
                                            <TableCell className="tabular-nums">
                                                {device.rejected + device.refused_upstream}
                                            </TableCell>
                                            <TableCell>
                                                {device.revoked ? (
                                                    <Badge variant="secondary">{t('sync.revoked')}</Badge>
                                                ) : device.quiet ? (
                                                    <Badge variant="destructive">{t('sync.quiet')}</Badge>
                                                ) : (
                                                    <Badge variant="outline">{t('sync.ok')}</Badge>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('sync.problems')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {problems.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('sync.no_problems')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('sync.device')}</TableHead>
                                        <TableHead>{t('sync.event')}</TableHead>
                                        <TableHead>{t('sync.outcome')}</TableHead>
                                        <TableHead>{t('sync.reason')}</TableHead>
                                        <TableHead>{t('sync.received')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {problems.map((problem) => (
                                        <TableRow key={`${problem.device_id}-${problem.sequence}`}>
                                            <TableCell dir="ltr" className="text-start">
                                                {problem.device_id} #{problem.sequence}
                                            </TableCell>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                {problem.event_type ?? none}
                                            </TableCell>
                                            <TableCell>
                                                <Badge
                                                    variant={
                                                        problem.outcome === 'conflict' ? 'secondary' : 'destructive'
                                                    }
                                                >
                                                    {t(`sync.outcome_${problem.outcome}`)}
                                                </Badge>
                                            </TableCell>
                                            <TableCell className="max-w-xs whitespace-normal">
                                                {problem.reason ?? none}
                                            </TableCell>
                                            <TableCell>{time(problem.received_at)}</TableCell>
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
