import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import AppLayout from '@/components/AppLayout';
import { FieldError } from '@/components/field-error';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

interface Device {
    id: string;
    office_id: string;
    kind: string;
    public_key: string;
    enrolled_at: string;
    revoked_at: string | null;
    revoked_after_sequence: number | null;
    revoked_reason: string | null;
    head_sequence: number | null;
    last_contact_at: string | null;
}

const KINDS = ['tablet', 'relay'];

export default function Devices({ devices, officeId }: { devices: Device[]; officeId: string }) {
    const { t } = useI18n();
    const time = (value: string | null) =>
        value === null ? '' : new Date(value).toLocaleString(document.documentElement.lang);

    return (
        <AppLayout title={t('devices.title')}>
            <div className="space-y-6">
                <Card>
                    <CardHeader>
                        <CardTitle>{t('devices.enrol')}</CardTitle>
                        <CardDescription>{t('devices.enrol_hint')}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <EnrolForm officeId={officeId} />
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('devices.enrolled')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {devices.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('devices.empty')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('devices.device')}</TableHead>
                                        <TableHead>{t('devices.office')}</TableHead>
                                        <TableHead>{t('devices.last_event')}</TableHead>
                                        <TableHead>{t('devices.status')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {devices.map((device) => (
                                        <TableRow key={device.id} className="align-top">
                                            <TableCell>
                                                <div dir="ltr" className="rtl:text-right font-medium">
                                                    {device.id}
                                                </div>
                                                <div className="text-muted-foreground">
                                                    {t(`devices.kinds.${device.kind}`)}
                                                </div>
                                            </TableCell>
                                            <TableCell dir="ltr" className="rtl:text-right">
                                                {device.office_id}
                                            </TableCell>
                                            <TableCell>
                                                {device.head_sequence
                                                    ? t('devices.last_event_value')
                                                          .replace('{sequence}', String(device.head_sequence))
                                                          .replace('{time}', time(device.last_contact_at))
                                                    : t('devices.none_yet')}
                                            </TableCell>
                                            <TableCell className="whitespace-normal">
                                                {device.revoked_at ? (
                                                    <div className="space-y-1">
                                                        <Badge variant="destructive">{t('devices.revoked')}</Badge>
                                                        <p className="text-muted-foreground">
                                                            {t('devices.revoked_detail')
                                                                .replace('{time}', time(device.revoked_at))
                                                                .replace(
                                                                    '{sequence}',
                                                                    String(device.revoked_after_sequence ?? 0),
                                                                )
                                                                .replace('{reason}', device.revoked_reason ?? '')}
                                                        </p>
                                                    </div>
                                                ) : (
                                                    <RevokeForm deviceId={device.id} />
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

function EnrolForm({ officeId }: { officeId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({
        device_id: '',
        office_id: officeId,
        kind: 'tablet',
        public_key: '',
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/devices', { onSuccess: () => reset('device_id', 'public_key') });
    }

    return (
        <form onSubmit={submit} className="grid gap-4 sm:grid-cols-3">
            <div className="space-y-2">
                <Label htmlFor="device_id">{t('devices.device_id')}</Label>
                <Input
                    id="device_id"
                    dir="ltr"
                    placeholder={t('devices.device_id_placeholder')}
                    value={data.device_id}
                    onChange={(event) => setData('device_id', event.target.value)}
                />
                <FieldError message={errors.device_id} />
            </div>
            <div className="space-y-2">
                <Label htmlFor="office_id">{t('devices.office')}</Label>
                <Input
                    id="office_id"
                    dir="ltr"
                    value={data.office_id}
                    onChange={(event) => setData('office_id', event.target.value)}
                />
                <FieldError message={errors.office_id} />
            </div>
            <div className="space-y-2">
                <Label htmlFor="kind">{t('devices.kind')}</Label>
                <NativeSelect
                    id="kind"
                    wrapperClassName="w-full"
                    value={data.kind}
                    onChange={(event) => setData('kind', event.target.value)}
                >
                    {KINDS.map((kind) => (
                        <NativeSelectOption key={kind} value={kind}>
                            {t(`devices.kinds.${kind}`)}
                        </NativeSelectOption>
                    ))}
                </NativeSelect>
            </div>
            <div className="space-y-2 sm:col-span-3">
                <Label htmlFor="public_key">{t('devices.public_key')}</Label>
                <Input
                    id="public_key"
                    dir="ltr"
                    className="font-mono text-xs"
                    value={data.public_key}
                    onChange={(event) => setData('public_key', event.target.value)}
                />
                <FieldError message={errors.public_key} />
            </div>
            <div className="sm:col-span-3">
                <Button type="submit" disabled={processing}>
                    {t('devices.submit')}
                </Button>
            </div>
        </form>
    );
}

function RevokeForm({ deviceId }: { deviceId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({ reason: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/devices/${deviceId}/revocation`);
    }

    return (
        <form onSubmit={submit} className="space-y-1">
            <div className="flex flex-wrap gap-2">
                <Input
                    aria-label={t('devices.reason')}
                    placeholder={t('devices.reason_placeholder')}
                    value={data.reason}
                    onChange={(event) => setData('reason', event.target.value)}
                    className="h-8 w-48"
                />
                <Button type="submit" variant="destructive" size="sm" disabled={processing}>
                    {t('devices.revoke')}
                </Button>
            </div>
            <FieldError message={errors.reason} />
        </form>
    );
}
