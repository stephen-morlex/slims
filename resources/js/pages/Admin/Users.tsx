import { Link, useForm } from '@inertiajs/react';
import { X } from 'lucide-react';
import type { FormEvent } from 'react';

import AppLayout from '@/components/AppLayout';
import { FieldError } from '@/components/field-error';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

interface Account {
    id: number;
    name: string;
    email: string;
    phone: string | null;
    last_active_at: string | null;
    disabled_at: string | null;
    disabled_reason: string | null;
    days_idle: number;
}

interface Role {
    id: number;
    role_code: string;
    role_name: string;
    jurisdiction_path: string | null;
}

const IDLE_WARNING_DAYS = 45;

export default function Users({ users }: { users: { account: Account; roles: Role[] }[] }) {
    const { t } = useI18n();

    return (
        <AppLayout title={t('users.title')}>
            <Card>
                <CardContent>
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t('users.user')}</TableHead>
                                <TableHead>{t('users.roles')}</TableHead>
                                <TableHead>{t('users.idle')}</TableHead>
                                <TableHead>{t('users.assign')}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {users.map(({ account, roles }) => (
                                <TableRow key={account.id} className="align-top">
                                    <TableCell>
                                        <div className="font-medium">{account.name}</div>
                                        <div dir="ltr" className="rtl:text-right text-muted-foreground">
                                            {account.email}
                                        </div>
                                        {account.disabled_at && (
                                            <Badge variant="destructive" className="mt-1">
                                                {t('users.disabled').replace('{reason}', account.disabled_reason ?? '')}
                                            </Badge>
                                        )}
                                    </TableCell>
                                    <TableCell>
                                        <div className="flex flex-wrap gap-1">
                                            {roles.length === 0 && (
                                                <span className="text-muted-foreground">{t('users.no_roles')}</span>
                                            )}
                                            {roles.map((role) => (
                                                <Badge key={role.id} variant="outline" className="gap-1 pe-1">
                                                    <span title={role.role_name}>{role.role_code}</span>
                                                    <span dir="ltr" className="text-muted-foreground">
                                                        {role.jurisdiction_path ?? t('users.national')}
                                                    </span>
                                                    <Link
                                                        href={`/role-assignments/${role.id}`}
                                                        method="delete"
                                                        as="button"
                                                        aria-label={t('users.revoke')}
                                                        title={t('users.revoke')}
                                                        className="rounded-sm p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
                                                    >
                                                        <X className="size-3" />
                                                    </Link>
                                                </Badge>
                                            ))}
                                        </div>
                                    </TableCell>
                                    <TableCell
                                        className={
                                            account.days_idle >= IDLE_WARNING_DAYS
                                                ? 'font-medium text-amber-700 tabular-nums dark:text-amber-400'
                                                : 'tabular-nums'
                                        }
                                    >
                                        {t('users.days').replace('{count}', String(account.days_idle))}
                                    </TableCell>
                                    <TableCell>
                                        <AssignRole userId={account.id} />
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                </CardContent>
            </Card>
        </AppLayout>
    );
}

function AssignRole({ userId }: { userId: number }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({ role_code: '', jurisdiction_path: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/users/${userId}/role-assignments`, { onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="space-y-1">
            <div className="flex flex-wrap gap-2">
                <Input
                    aria-label={t('users.role')}
                    placeholder={t('users.role_placeholder')}
                    dir="ltr"
                    value={data.role_code}
                    onChange={(event) => setData('role_code', event.target.value.toUpperCase())}
                    className="h-8 w-28"
                />
                <Input
                    aria-label={t('users.jurisdiction')}
                    placeholder={t('users.jurisdiction_placeholder')}
                    dir="ltr"
                    value={data.jurisdiction_path}
                    onChange={(event) => setData('jurisdiction_path', event.target.value)}
                    className="h-8 w-44"
                />
                <Button type="submit" size="sm" disabled={processing}>
                    {t('users.assign_button')}
                </Button>
            </div>
            <FieldError message={errors.role_code ?? errors.jurisdiction_path} />
        </form>
    );
}
