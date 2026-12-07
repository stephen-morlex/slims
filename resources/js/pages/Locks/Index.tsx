import { Link, useForm } from '@inertiajs/react';
import { Clock } from 'lucide-react';
import type { FormEvent } from 'react';

import AppLayout from '@/components/AppLayout';
import { FieldError } from '@/components/field-error';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

interface HeldLock {
    id: string;
    parcel_id: string;
    county: string;
    payam: string;
    case_ref: string;
    expires_at: string;
    minutes_left: number;
}

interface Props {
    locks: HeldLock[];
    officeId: string;
    issuesLocks: boolean;
    warningMinutes: number;
}

export default function Locks({ locks, officeId, issuesLocks, warningMinutes }: Props) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({ parcel_id: '', case_ref: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/parcel-locks', { onSuccess: () => reset() });
    }

    const expiring = locks.filter((lock) => lock.minutes_left < warningMinutes);

    return (
        <AppLayout title={t('locks.title')}>
            <div className="space-y-6">
                {expiring.length > 0 && (
                    <Alert>
                        <Clock className="text-amber-600 dark:text-amber-400" />
                        <AlertTitle>
                            {(expiring.length === 1 ? t('locks.expiring_one') : t('locks.expiring_many'))
                                .replace('{count}', String(expiring.length))
                                .replace('{minutes}', String(warningMinutes))}
                        </AlertTitle>
                        <AlertDescription>{t('locks.expiring_hint')}</AlertDescription>
                    </Alert>
                )}

                <Card>
                    <CardHeader>
                        <CardTitle>{t('locks.request')}</CardTitle>
                        <CardDescription>
                            {t('locks.hint').replace('{office}', officeId)}{' '}
                            {issuesLocks ? t('locks.issues_here') : t('locks.issues_upstream')}
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <form onSubmit={submit} className="grid gap-4 sm:grid-cols-[2fr_1fr_auto] sm:items-end">
                            <div className="space-y-2">
                                <Label htmlFor="parcel_id">{t('locks.parcel_id')}</Label>
                                <Input
                                    id="parcel_id"
                                    dir="ltr"
                                    className="font-mono text-xs"
                                    value={data.parcel_id}
                                    onChange={(event) => setData('parcel_id', event.target.value.trim())}
                                />
                            </div>
                            <div className="space-y-2">
                                <Label htmlFor="case_ref">{t('locks.case_ref')}</Label>
                                <Input
                                    id="case_ref"
                                    dir="ltr"
                                    placeholder={t('locks.case_ref_placeholder')}
                                    value={data.case_ref}
                                    onChange={(event) => setData('case_ref', event.target.value)}
                                />
                            </div>
                            <Button type="submit" disabled={processing}>
                                {t('locks.submit')}
                            </Button>
                            <div className="sm:col-span-3">
                                <FieldError message={errors.parcel_id} />
                                <FieldError message={errors.case_ref} />
                            </div>
                        </form>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('locks.held')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        {locks.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('locks.empty')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('locks.parcel')}</TableHead>
                                        <TableHead>{t('locks.case')}</TableHead>
                                        <TableHead>{t('locks.expires')}</TableHead>
                                        <TableHead>
                                            <span className="sr-only">{t('locks.release')}</span>
                                        </TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {locks.map((lock) => (
                                        <TableRow key={lock.id}>
                                            <TableCell>
                                                <Link
                                                    href={`/parcels/${lock.parcel_id}`}
                                                    dir="ltr"
                                                    className="block rtl:text-right font-mono text-xs underline-offset-4 hover:underline"
                                                >
                                                    {lock.parcel_id}
                                                </Link>
                                                <div className="text-muted-foreground">
                                                    {lock.payam}, {lock.county}
                                                </div>
                                            </TableCell>
                                            <TableCell dir="ltr" className="rtl:text-right">
                                                {lock.case_ref}
                                            </TableCell>
                                            <TableCell>
                                                <Badge
                                                    variant={
                                                        lock.minutes_left < warningMinutes ? 'destructive' : 'outline'
                                                    }
                                                    className="tabular-nums"
                                                >
                                                    {t('locks.minutes_left').replace(
                                                        '{minutes}',
                                                        String(lock.minutes_left),
                                                    )}
                                                </Badge>
                                            </TableCell>
                                            <TableCell className="text-end">
                                                <Link
                                                    href={`/parcel-locks/${lock.id}`}
                                                    method="delete"
                                                    as="button"
                                                    className={buttonVariants({ variant: 'outline', size: 'sm' })}
                                                >
                                                    {t('locks.release')}
                                                </Link>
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
